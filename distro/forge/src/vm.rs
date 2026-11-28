//! Trying an ISO in QEMU: an unattended install, then a boot of the installed disk with
//! a look at what runs. Talks to the machine over its serial console.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::build::run;

/// Firmware as Arch and as Debian and Ubuntu install it: the code, and the variables to copy.
const FIRMWARE: &[(&str, &str)] = &[
    (
        "/usr/share/edk2/x64/OVMF_CODE.4m.fd",
        "/usr/share/edk2/x64/OVMF_VARS.4m.fd",
    ),
    (
        "/usr/share/OVMF/OVMF_CODE_4M.fd",
        "/usr/share/OVMF/OVMF_VARS_4M.fd",
    ),
    ("/usr/share/OVMF/OVMF_CODE.fd", "/usr/share/OVMF/OVMF_VARS.fd"),
];

fn io<T>(result: std::io::Result<T>, what: &Path) -> Result<T, String> {
    result.map_err(|err| format!("{}: {err}", what.display()))
}

/// The arguments every machine gets: UEFI, 4 GiB, the disk as /dev/vda, a network.
/// `dir` keeps the firmware's variables, so the boot entry an install made is still there.
fn machine(dir: &Path, disk: &Path) -> Result<Command, String> {
    let (code, vars_from) = FIRMWARE
        .iter()
        .find(|(code, _)| Path::new(code).is_file())
        .ok_or("no UEFI firmware found, install edk2-ovmf (Arch) or ovmf (Ubuntu)")?;
    let vars = dir.join("vars.fd");
    if !vars.is_file() {
        io(std::fs::copy(vars_from, &vars), Path::new(vars_from))?;
    }

    let mut qemu = Command::new("qemu-system-x86_64");
    qemu.args(["-machine", "q35", "-m", "4096", "-smp", "4"]);
    // without KVM it still runs, many times slower
    let kvm = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/kvm")
        .is_ok();
    if kvm {
        qemu.args(["-enable-kvm", "-cpu", "host"]);
    } else {
        eprintln!("tauos-forge: /dev/kvm is not usable, this will be slow");
        qemu.args(["-cpu", "max"]);
    }
    qemu.arg("-drive")
        .arg(format!("if=pflash,format=raw,readonly=on,file={code}"))
        .arg("-drive")
        .arg(format!("if=pflash,format=raw,file={}", vars.display()))
        .arg("-drive")
        .arg(format!("if=virtio,format=qcow2,file={}", disk.display()))
        .args(["-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0"])
        .args(["-display", "none", "-serial", "stdio", "-no-reboot"]);
    Ok(qemu)
}

/// A running machine and everything its serial console has printed so far.
struct Console {
    child: Child,
    stdin: ChildStdin,
    seen: Arc<Mutex<Vec<u8>>>,
}

impl Console {
    fn start(mut qemu: Command, log: &Path) -> Result<Console, String> {
        let mut child = qemu
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|err| format!("qemu-system-x86_64: {err}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let mut stdout = child.stdout.take().ok_or("no stdout")?;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let mut file = io(std::fs::File::create(log), log)?;
        let shared = seen.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = stdout.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                let _ = file.write_all(&chunk[..n]);
                let _ = std::io::stdout().write_all(&chunk[..n]);
                let _ = std::io::stdout().flush();
                shared.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
        Ok(Console { child, stdin, seen })
    }

    fn len(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    fn text_from(&self, from: usize) -> String {
        String::from_utf8_lossy(&self.seen.lock().unwrap()[from..]).into_owned()
    }

    /// Waits until one of the needles shows up after `from`. `Ok(None)` when the machine
    /// went off first.
    fn wait_for(&mut self, needles: &[&str], from: usize, limit: Duration) -> Result<Option<String>, String> {
        let start = Instant::now();
        let longest = needles.iter().map(|needle| needle.len()).max().unwrap_or(0);
        let mut from = from;
        loop {
            let off = self.child.try_wait().map_err(|err| err.to_string())?.is_some();
            if off {
                // the last lines may still be on their way from the reader thread
                std::thread::sleep(Duration::from_millis(300));
            }
            let end = self.len();
            let text = self.text_from(from);
            if let Some(found) = needles.iter().find(|needle| text.contains(**needle)) {
                return Ok(Some(found.to_string()));
            }
            if off {
                return Ok(None);
            }
            if start.elapsed() > limit {
                return Err(format!(
                    "waited {} s for {}",
                    limit.as_secs(),
                    needles.join(" or ")
                ));
            }
            // next time only what is new, plus enough to catch a needle cut in two
            from = from.max(end.saturating_sub(longest));
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn send(&mut self, line: &str) -> Result<(), String> {
        self.stdin
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|err| format!("the serial console: {err}"))
    }

    /// Runs a command in the logged-in shell and returns what it printed.
    fn ask(&mut self, command: &str, limit: Duration) -> Result<String, String> {
        let from = self.len();
        // the shell works out the marker, so the echo of this line does not contain it
        self.send(&format!("{command}; echo done-$((40+2))"))?;
        match self.wait_for(&["done-42"], from, limit)? {
            Some(_) => Ok(self.text_from(from)),
            None => Err(format!("the machine went off during: {command}")),
        }
    }

    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The kernel, the initramfs and the UUID an archiso image is found by.
fn unpack(iso: &Path, dir: &Path) -> Result<(PathBuf, PathBuf, String), String> {
    let listing = Command::new("bsdtar")
        .arg("-tf")
        .arg(iso)
        .output()
        .map_err(|err| format!("bsdtar: {err}"))?;
    let listing = String::from_utf8_lossy(&listing.stdout).into_owned();
    let find = |end: &str| {
        listing
            .lines()
            .find(|line| line.ends_with(end))
            .map(str::to_string)
            .ok_or_else(|| format!("{} has no {end}", iso.display()))
    };
    let (kernel, initramfs, uuid) = (
        find("/vmlinuz-linux")?,
        find("/initramfs-linux.img")?,
        find(".uuid")?,
    );
    run(Command::new("bsdtar")
        .arg("-xf")
        .arg(iso)
        .arg("-C")
        .arg(dir)
        .args([&kernel, &initramfs]))?;
    let uuid = Path::new(&uuid)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    Ok((dir.join(kernel), dir.join(initramfs), uuid))
}

/// Boots the ISO with an empty disk and a plan, and lets the live system install by itself.
pub fn install(iso: &Path, plan: &Path, dir: &Path) -> Result<PathBuf, String> {
    io(std::fs::create_dir_all(dir), dir)?;
    let disk = dir.join("disk.qcow2");
    let _ = std::fs::remove_file(&disk);
    let _ = std::fs::remove_file(dir.join("vars.fd"));
    run(Command::new("qemu-img")
        .args(["create", "-q", "-f", "qcow2"])
        .arg(&disk)
        .arg("32G"))?;

    // The plan travels on a small FAT disk the live system finds by its label
    let plan_disk = dir.join("plan.img");
    let _ = std::fs::remove_file(&plan_disk);
    run(Command::new("truncate").args(["-s", "16M"]).arg(&plan_disk))?;
    run(Command::new("mkfs.fat")
        .args(["-n", "TAUPLAN"])
        .arg(&plan_disk)
        .stdout(Stdio::null()))?;
    run(Command::new("mcopy")
        .arg("-i")
        .arg(&plan_disk)
        .arg(plan)
        .arg("::plan.toml"))?;

    let (kernel, initramfs, uuid) = unpack(iso, dir)?;
    let mut qemu = machine(dir, &disk)?;
    qemu.arg("-drive")
        .arg(format!(
            "if=virtio,format=raw,readonly=on,file={}",
            plan_disk.display()
        ))
        .arg("-cdrom")
        .arg(iso)
        .arg("-kernel")
        .arg(kernel)
        .arg("-initrd")
        .arg(initramfs)
        .arg("-append")
        .arg(format!(
            "archisobasedir=tauos archisosearchuuid={uuid} console=ttyS0,115200 tauos.autoinstall"
        ));

    let mut console = Console::start(qemu, &dir.join("install.log"))?;
    let outcome = console.wait_for(
        &["tauos-autoinstall: done", "tauos-autoinstall: failed"],
        0,
        Duration::from_secs(40 * 60),
    );
    // give it a moment to power off by itself, so the disk is written out
    let _ = console.wait_for(&["reboot: Power down"], 0, Duration::from_secs(60));
    console.stop();
    match outcome? {
        Some(found) if found.ends_with("done") => Ok(disk),
        Some(_) => Err("the install failed, see the log above".to_string()),
        None => Err("the machine went off before the install said how it went".to_string()),
    }
}

/// Asks QEMU for a picture of the screen.
fn screenshot(socket: &Path, to: &Path) -> Result<(), String> {
    let mut qmp = io(UnixStream::connect(socket), socket)?;
    let _ = qmp.set_read_timeout(Some(Duration::from_secs(20)));
    let mut answer = [0u8; 4096];
    let mut talk = |line: String| -> Result<String, String> {
        if !line.is_empty() {
            qmp.write_all(line.as_bytes()).map_err(|err| err.to_string())?;
        }
        let n = qmp
            .read(&mut answer)
            .map_err(|err| format!("QEMU did not answer: {err}"))?;
        Ok(String::from_utf8_lossy(&answer[..n]).into_owned())
    };
    talk(String::new())?;
    talk("{\"execute\":\"qmp_capabilities\"}\n".to_string())?;
    let said = talk(format!(
        "{{\"execute\":\"screendump\",\"arguments\":{{\"filename\":\"{}\",\"format\":\"png\"}}}}\n",
        to.display()
    ))?;
    if said.contains("\"error\"") {
        return Err(format!("screendump: {}", said.trim()));
    }
    Ok(())
}

/// Boots the ISO the way a stick boots, through its own boot menu, and takes a picture of
/// the screen once the live system had time to come up.
pub fn live(iso: &Path, dir: &Path) -> Result<PathBuf, String> {
    io(std::fs::create_dir_all(dir), dir)?;
    let disk = dir.join("live.qcow2");
    let _ = std::fs::remove_file(&disk);
    let _ = std::fs::remove_file(dir.join("vars.fd"));
    run(Command::new("qemu-img")
        .args(["create", "-q", "-f", "qcow2"])
        .arg(&disk)
        .arg("1G"))?;
    let socket = dir.join("qmp.sock");
    let _ = std::fs::remove_file(&socket);
    let mut qemu = machine(dir, &disk)?;
    qemu.arg("-cdrom")
        .arg(iso)
        .args(["-device", "virtio-vga"])
        .arg("-qmp")
        .arg(format!("unix:{},server,nowait", socket.display()));

    let console = Console::start(qemu, &dir.join("live.log"))?;
    std::thread::sleep(Duration::from_secs(90));
    let picture = dir.join("live.png");
    let result = screenshot(&socket, &picture);
    console.stop();
    let _ = std::fs::remove_file(dir.join("vars.fd"));
    result.map(|_| picture)
}

/// What a booted TauOS is asked, and the words that must be in the answer.
const CHECKS: &[(&str, &str, &str)] = &[
    (
        "the system came up",
        "systemctl is-system-running --wait",
        "running",
    ),
    (
        "Hyprland runs",
        "pgrep -x Hyprland >/dev/null && echo hyprland-$((1+1))",
        "hyprland-2",
    ),
    (
        "Hyprland has a screen",
        "hyprctl -i 0 -j monitors | tr -d ' \\n'",
        "\"name\":",
    ),
    (
        "the config loaded without errors",
        "[ -z \"$(hyprctl -i 0 configerrors)\" ] && echo config-$((1+1))",
        "config-2",
    ),
    (
        "taud runs",
        "pgrep -x taud >/dev/null && echo taud-$((1+1))",
        "taud-2",
    ),
    ("the theme is applied", "tau theme", "nebula"),
];

/// Boots an installed disk, logs in on the serial console and runs the checks. Returns
/// the checks that failed.
pub fn boot(dir: &Path, user: &str, password: &str) -> Result<Vec<String>, String> {
    let disk = dir.join("disk.qcow2");
    let socket = dir.join("qmp.sock");
    let _ = std::fs::remove_file(&socket);
    let mut qemu = machine(dir, &disk)?;
    qemu.args(["-device", "virtio-vga"])
        .arg("-qmp")
        .arg(format!("unix:{},server,nowait", socket.display()));

    let mut console = Console::start(qemu, &dir.join("boot.log"))?;
    let minute = Duration::from_secs(60);
    let result = (|| -> Result<Vec<String>, String> {
        if console.wait_for(&["login:"], 0, 10 * minute)?.is_none() {
            return Err("the machine went off before a login prompt".to_string());
        }
        let from = console.len();
        console.send(user)?;
        console.wait_for(&["Password:"], from, minute)?;
        console.send(password)?;
        // The user's shell may take a while to accept input on a serial line, and the
        // checks are written for a plain one: wait for it, then swap it for bash.
        let from = console.len();
        let _ = console.wait_for(&["Welcome to fish", "$ ", "# "], from, minute / 2);
        std::thread::sleep(Duration::from_secs(2));
        let from = console.len();
        console.send("exec bash --norc --noprofile")?;
        if console.wait_for(&["bash-"], from, 2 * minute)?.is_none() {
            return Err("the machine went off after the login".to_string());
        }
        std::thread::sleep(Duration::from_secs(1));
        console.ask("export PS1='$ ' TERM=dumb; stty -echo cols 200", minute)?;
        // the session starts after the login prompt shows; give Hyprland time to come up
        console.ask(
            "for i in $(seq 30); do pgrep -x Hyprland >/dev/null && break; sleep 2; done; sleep 5",
            3 * minute,
        )?;

        let mut failed = Vec::new();
        for (name, command, expect) in CHECKS {
            let answer = console.ask(command, 5 * minute)?;
            if !answer.contains(expect) {
                failed.push(name.to_string());
            }
        }

        // what was drawn: the empty desktop, then with a terminal on it
        if let Err(err) = screenshot(&socket, &dir.join("desktop.png")) {
            eprintln!("tauos-forge: {err}");
        }
        console.ask(
            "hyprctl -i 0 dispatch 'hl.dsp.exec_cmd(\"alacritty\")'; sleep 8",
            minute,
        )?;
        if !console
            .ask("hyprctl -i 0 -j clients", minute)?
            .contains("Alacritty")
        {
            failed.push("a terminal opens".to_string());
        }
        if let Err(err) = screenshot(&socket, &dir.join("terminal.png")) {
            eprintln!("tauos-forge: {err}");
        }

        // for whoever reads the log
        for command in [
            "systemctl --failed --no-pager",
            "loginctl list-sessions --no-pager",
            "journalctl -b -u greetd --no-pager | tail -n 40",
            "ls -la ~/.config/hypr ~/.config/hypr/tau",
            "hyprctl -i 0 configerrors",
            "hyprctl -i 0 version | head -3",
            "journalctl -b -p warning --no-pager | tail -60",
            "tail -n 80 $XDG_RUNTIME_DIR/hypr/*/hyprland.log",
        ] {
            let _ = console.ask(command, 2 * minute);
        }
        Ok(failed)
    })();
    console.stop();
    result
}
