//! Trying an ISO in QEMU: an unattended install and a boot of the installed disk with a
//! look at what runs, over the serial console; and an install through the installer's
//! window, with keys pressed and pictures taken over QEMU's control socket.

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

/// QEMU's control socket: pictures of the screen, and keys pressed on its keyboard.
struct Qmp {
    socket: UnixStream,
}

impl Qmp {
    /// QEMU makes the socket a moment after it starts.
    fn connect(path: &Path) -> Result<Qmp, String> {
        let start = Instant::now();
        let socket = loop {
            match UnixStream::connect(path) {
                Ok(socket) => break socket,
                Err(err) if start.elapsed() > Duration::from_secs(20) => return io(Err(err), path),
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        };
        let _ = socket.set_read_timeout(Some(Duration::from_secs(30)));
        let mut qmp = Qmp { socket };
        qmp.answer()?;
        qmp.command("{\"execute\":\"qmp_capabilities\"}")?;
        Ok(qmp)
    }

    /// Reads until QEMU answers; events it reports in between are skipped.
    fn answer(&mut self) -> Result<String, String> {
        let mut text = String::new();
        let mut chunk = [0u8; 4096];
        loop {
            let n = self
                .socket
                .read(&mut chunk)
                .map_err(|err| format!("QEMU did not answer: {err}"))?;
            if n == 0 {
                return Err("QEMU closed its control socket".to_string());
            }
            text.push_str(&String::from_utf8_lossy(&chunk[..n]));
            let answered = text.lines().any(|line| {
                line.contains("\"return\"") || line.contains("\"error\"") || line.contains("\"QMP\"")
            });
            if answered && text.ends_with('\n') {
                return Ok(text);
            }
        }
    }

    fn command(&mut self, json: &str) -> Result<String, String> {
        self.socket
            .write_all(format!("{json}\n").as_bytes())
            .map_err(|err| err.to_string())?;
        let said = self.answer()?;
        if said.contains("\"error\"") {
            return Err(format!("{json}: {}", said.trim()));
        }
        Ok(said)
    }

    fn screenshot(&mut self, to: &Path) -> Result<(), String> {
        self.command(&format!(
            "{{\"execute\":\"screendump\",\"arguments\":{{\"filename\":\"{}\",\"format\":\"png\"}}}}",
            to.display()
        ))
        .map(|_| ())
    }

    /// Presses keys together, like `["ctrl", "ret"]`. The names are QEMU's key codes.
    fn press(&mut self, keys: &[&str]) -> Result<(), String> {
        let keys: Vec<String> = keys
            .iter()
            .map(|key| format!("{{\"type\":\"qcode\",\"data\":\"{key}\"}}"))
            .collect();
        self.command(&format!(
            "{{\"execute\":\"send-key\",\"arguments\":{{\"keys\":[{}]}}}}",
            keys.join(",")
        ))?;
        std::thread::sleep(Duration::from_millis(250));
        Ok(())
    }

    /// Types lowercase letters and digits, one key each.
    fn write(&mut self, text: &str) -> Result<(), String> {
        text.chars()
            .try_for_each(|c| self.press(&[c.to_string().as_str()]))
    }
}

/// The user the window test makes. Its password is the same word.
const WINDOW_USER: &str = "tester";

/// Boots the ISO the way a stick boots, through its own boot menu, and installs by
/// pressing keys in the installer's window. Then boots what was installed and logs in.
/// Every page becomes a picture in `dir`; looking at them is the check.
pub fn window(iso: &Path, dir: &Path) -> Result<Vec<PathBuf>, String> {
    io(std::fs::create_dir_all(dir), dir)?;
    let work = dir.join("window");
    let _ = std::fs::remove_dir_all(&work);
    io(std::fs::create_dir_all(&work), &work)?;
    let disk = work.join("disk.qcow2");
    run(Command::new("qemu-img")
        .args(["create", "-q", "-f", "qcow2"])
        .arg(&disk)
        .arg("32G"))?;
    let socket = work.join("qmp.sock");
    let display = |qemu: &mut Command| {
        qemu.args(["-device", "virtio-vga"])
            .arg("-qmp")
            .arg(format!("unix:{},server,nowait", socket.display()));
    };
    let second = Duration::from_secs(1);
    let shoot = |qmp: &mut Qmp, name: &str| qmp.screenshot(&dir.join(format!("window-{name}.png")));

    let mut qemu = machine(&work, &disk)?;
    qemu.arg("-cdrom").arg(iso);
    display(&mut qemu);
    let mut console = Console::start(qemu, &dir.join("window.log"))?;
    let installed = (|| -> Result<(), String> {
        let mut qmp = Qmp::connect(&socket)?;
        // the boot menu, the live system, Hyprland, the window
        std::thread::sleep(100 * second);
        // Enter on the first page is the simple install
        shoot(&mut qmp, "1-welcome")?;
        qmp.press(&["ret"])?;
        std::thread::sleep(2 * second);
        shoot(&mut qmp, "2-keyboard")?;
        qmp.press(&["ret"])?;
        std::thread::sleep(2 * second);
        // the user name has the focus; the computer's name is filled in already
        for _ in 0..3 {
            qmp.write(WINDOW_USER)?;
            qmp.press(&["tab"])?;
        }
        std::thread::sleep(second);
        shoot(&mut qmp, "3-user")?;
        // the focus is in the computer's name now, the last field, where Enter goes on
        qmp.press(&["ret"])?;
        std::thread::sleep(2 * second);
        // the machine has one disk, so it is chosen already
        shoot(&mut qmp, "4-disk")?;
        qmp.press(&["ret"])?;
        std::thread::sleep(3 * second);
        shoot(&mut qmp, "5-programs")?;
        qmp.press(&["ret"])?;
        std::thread::sleep(5 * second);
        shoot(&mut qmp, "6-summary")?;
        qmp.press(&["ctrl", "ret"])?;
        std::thread::sleep(45 * second);
        shoot(&mut qmp, "8-installing")?;

        // Enter does nothing while it installs and restarts once it is done, which ends
        // this QEMU. A picture before every second Enter, so the last page is on one.
        let start = Instant::now();
        let mut round = 0;
        while console.child.try_wait().map_err(|err| err.to_string())?.is_none() {
            if start.elapsed() > Duration::from_secs(45 * 60) {
                return Err("the install in the window did not end, see window-9-end.png".to_string());
            }
            std::thread::sleep(15 * second);
            round += 1;
            if qmp.screenshot(&dir.join("window-9-end.png")).is_err() {
                break;
            }
            if round % 2 == 0 && qmp.press(&["ret"]).is_err() {
                break;
            }
        }
        Ok(())
    })();
    console.stop();
    installed?;

    // what the window installed: its login, then the desktop with a terminal
    let _ = std::fs::remove_file(&socket);
    let mut qemu = machine(&work, &disk)?;
    display(&mut qemu);
    let console = Console::start(qemu, &dir.join("window-boot.log"))?;
    let booted = (|| -> Result<(), String> {
        let mut qmp = Qmp::connect(&socket)?;
        std::thread::sleep(60 * second);
        shoot(&mut qmp, "10-login")?;
        // the login screen knows who logs in: the password and Enter are all it takes
        qmp.write(WINDOW_USER)?;
        std::thread::sleep(second);
        shoot(&mut qmp, "10b-password")?;
        qmp.press(&["ret"])?;
        std::thread::sleep(30 * second);
        shoot(&mut qmp, "11-desktop")?;
        qmp.press(&["meta_l", "ret"])?;
        std::thread::sleep(10 * second);
        shoot(&mut qmp, "12-terminal")
    })();
    console.stop();
    booted?;

    let mut pictures: Vec<PathBuf> = io(std::fs::read_dir(dir), dir)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("window-") && name.ends_with(".png")
        })
        .collect();
    pictures.sort();
    Ok(pictures)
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
    (
        "tau-shell runs",
        "pgrep -x tau-shell >/dev/null && echo shell-$((1+1))",
        "shell-2",
    ),
    (
        "the frame is on the screen, with its four zones",
        "hyprctl -i 0 layers | grep -c 'tau-frame\\|tau-zone'",
        "5",
    ),
    (
        // the shell's own surface, or the wallpaper engine's where that is installed
        "something is behind the windows",
        "hyprctl -i 0 layers | grep -c 'tau-wallpaper\\|namespace: glint'",
        "1",
    ),
    ("the theme is applied", "tau theme", "nebula"),
];

/// Starts the installed disk as far as the login prompt, and takes pictures of the screen
/// in its first seconds: one of them has the boot menu on it. `name` goes into the file
/// names.
pub fn starts(dir: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
    let disk = dir.join("disk.qcow2");
    let socket = dir.join("qmp.sock");
    let _ = std::fs::remove_file(&socket);
    let mut qemu = machine(dir, &disk)?;
    qemu.args(["-device", "virtio-vga"])
        .arg("-qmp")
        .arg(format!("unix:{},server,nowait", socket.display()));

    let mut console = Console::start(qemu, &dir.join(format!("starts-{name}.log")))?;
    let result = (|| -> Result<Vec<PathBuf>, String> {
        let mut qmp = Qmp::connect(&socket)?;
        let mut pictures = Vec::new();
        // the menu stays for three seconds, some time after the firmware is through
        for shot in 1..=8 {
            std::thread::sleep(Duration::from_millis(900));
            let to = dir.join(format!("menu-{name}-{shot}.png"));
            if qmp.screenshot(&to).is_ok() {
                pictures.push(to);
            }
        }
        if console
            .wait_for(&["login:"], 0, Duration::from_secs(600))?
            .is_none()
        {
            return Err(format!("with {name} the machine went off before a login prompt"));
        }
        Ok(pictures)
    })();
    console.stop();
    result
}

/// Boots an installed disk, logs in on the serial console and runs the checks. Returns
/// the checks that failed.
pub fn boot(
    dir: &Path,
    user: &str,
    password: &str,
    terminal: &str,
    packages: &[String],
) -> Result<Vec<String>, String> {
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
        let mut qmp = Qmp::connect(&socket)?;
        if let Err(err) = qmp.screenshot(&dir.join("desktop.png")) {
            eprintln!("tauos-forge: {err}");
        }
        // the terminal the plan chose, started the way Super+Return starts it
        console.ask(
            &format!("hyprctl -i 0 dispatch 'hl.dsp.exec_cmd(\"{terminal}\")'; sleep 8"),
            minute,
        )?;
        let clients = console.ask("hyprctl -i 0 -j clients", minute)?.to_lowercase();
        if !clients.contains(&format!("\"class\": \"{terminal}\""))
            && !clients.contains(&format!(".{terminal}\""))
        {
            failed.push(format!("{terminal} opens"));
        }
        // what the plan picked on top has to be installed
        for package in packages {
            let asked = format!("pacman -Q {package} >/dev/null 2>&1 && echo there-$((1+1))");
            if !console.ask(&asked, minute)?.contains("there-2") {
                failed.push(format!("{package} is installed"));
            }
        }
        // the wallpaper engine comes built: every library it was built against has to be here
        if packages.iter().any(|package| package == "glint") {
            let missing = "ldd /usr/bin/glint | grep -c 'not found'; echo libraries-$((1+1))";
            let answer = console.ask(missing, minute)?;
            if !answer.contains("libraries-2") || !answer.lines().any(|line| line.trim() == "0") {
                failed.push("glint finds its libraries".to_string());
            }
        }
        let named =
            format!("grep -q 'terminal = \"{terminal}\"' ~/.config/tau/tau.toml && echo named-$((1+1))");
        if !console.ask(&named, minute)?.contains("named-2") {
            failed.push("the settings name the terminal".to_string());
        }
        if let Err(err) = qmp.screenshot(&dir.join("terminal.png")) {
            eprintln!("tauos-forge: {err}");
        }

        // the power menu, opened and closed by the command that talks to the shell
        console.ask("tau shell toggle power-menu; sleep 4", minute)?;
        if !console
            .ask("hyprctl -i 0 layers | grep -c 'tau-menu\\|tau-catch'", minute)?
            .contains('2')
        {
            failed.push("the power menu opens".to_string());
        }
        if let Err(err) = qmp.screenshot(&dir.join("power.png")) {
            eprintln!("tauos-forge: {err}");
        }
        console.ask("tau shell toggle power-menu; sleep 3", minute)?;
        if console
            .ask(
                "hyprctl -i 0 layers | grep -q tau-menu && echo still-$((1+1))",
                minute,
            )?
            .contains("still-2")
        {
            failed.push("the power menu closes".to_string());
        }

        // a change of the volume shows as a line at the bottom, where there is sound
        let sound = "wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.4 && sleep 1 && wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.6 && sleep 1.2 && echo sound-$((1+1))";
        if console.ask(sound, minute)?.contains("sound-2") {
            if !console
                .ask("hyprctl -i 0 layers | grep -c tau-osd", minute)?
                .contains('1')
            {
                failed.push("the volume line shows".to_string());
            }
            if let Err(err) = qmp.screenshot(&dir.join("osd.png")) {
                eprintln!("tauos-forge: {err}");
            }
            console.ask("sleep 3", minute)?;
            if console
                .ask(
                    "hyprctl -i 0 layers | grep -q tau-osd && echo still-$((1+1))",
                    minute,
                )?
                .contains("still-2")
            {
                failed.push("the volume line goes again".to_string());
            }
        }

        // the control center: it takes the power menu's place, and Escape is not needed
        console.ask(
            "tau shell toggle power-menu; tau shell toggle control-center; sleep 4",
            minute,
        )?;
        let layers = console.ask("hyprctl -i 0 layers", minute)?;
        if !layers.contains("tau-control") || layers.contains("tau-menu") {
            failed.push("the control center opens in the power menu's place".to_string());
        }
        if let Err(err) = qmp.screenshot(&dir.join("control.png")) {
            eprintln!("tauos-forge: {err}");
        }
        console.ask("tau shell close control-center; sleep 3", minute)?;
        if console
            .ask(
                "hyprctl -i 0 layers | grep -q 'tau-control\\|tau-catch' && echo still-$((1+1))",
                minute,
            )?
            .contains("still-2")
        {
            failed.push("the control center closes".to_string());
        }

        // a program says something: a card shows, the history keeps it, the card goes
        let notify = "busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Notify 'susssasa{sv}i' forge 0 '' 'It works' 'A notification from the test.' 2 open Open 0 9000 >/dev/null && echo sent-$((1+1)); sleep 3";
        if console.ask(notify, minute)?.contains("sent-2") {
            if !console
                .ask("hyprctl -i 0 layers | grep -c tau-notifications", minute)?
                .contains('1')
            {
                failed.push("a notification shows".to_string());
            }
            if let Err(err) = qmp.screenshot(&dir.join("notification.png")) {
                eprintln!("tauos-forge: {err}");
            }
            console.ask("tau shell toggle notifications; sleep 3", minute)?;
            if !console
                .ask("hyprctl -i 0 layers | grep -c tau-history", minute)?
                .contains('1')
            {
                failed.push("the notification history opens".to_string());
            }
            if let Err(err) = qmp.screenshot(&dir.join("history.png")) {
                eprintln!("tauos-forge: {err}");
            }
            console.ask("tau shell toggle notifications; sleep 8", minute)?;
            if console
                .ask(
                    "hyprctl -i 0 layers | grep -q 'tau-notifications\\|tau-history' && echo still-$((1+1))",
                    minute,
                )?
                .contains("still-2")
            {
                failed.push("the notification and its history go again".to_string());
            }
        } else {
            failed.push("the notification service answers".to_string());
        }

        // the dashboard, under the clock
        console.ask("tau shell toggle dashboard; sleep 4", minute)?;
        if !console
            .ask("hyprctl -i 0 layers | grep -c tau-dashboard", minute)?
            .contains('1')
        {
            failed.push("the dashboard opens".to_string());
        }
        if let Err(err) = qmp.screenshot(&dir.join("dashboard.png")) {
            eprintln!("tauos-forge: {err}");
        }
        console.ask("tau shell toggle dashboard; sleep 3", minute)?;
        if console
            .ask(
                "hyprctl -i 0 layers | grep -q tau-dashboard && echo still-$((1+1))",
                minute,
            )?
            .contains("still-2")
        {
            failed.push("the dashboard closes".to_string());
        }

        // every key at a glance, over everything
        console.ask("tau shell toggle hotkeys; sleep 4", minute)?;
        if !console
            .ask("hyprctl -i 0 layers | grep -c tau-hotkeys", minute)?
            .contains('1')
        {
            failed.push("the hotkey overlay opens".to_string());
        }
        if let Err(err) = qmp.screenshot(&dir.join("hotkeys.png")) {
            eprintln!("tauos-forge: {err}");
        }
        console.ask("tau shell toggle hotkeys; sleep 3", minute)?;
        if console
            .ask(
                "hyprctl -i 0 layers | grep -q tau-hotkeys && echo still-$((1+1))",
                minute,
            )?
            .contains("still-2")
        {
            failed.push("the hotkey overlay closes".to_string());
        }

        // the launcher, opened the way Super+Space opens it, and closed the same way
        let open = "tau shell toggle launcher; sleep 4";
        console.ask(open, minute)?;
        if !console
            .ask("hyprctl -i 0 layers | grep -c tau-launcher", minute)?
            .contains('1')
        {
            failed.push("the launcher opens".to_string());
        }
        if let Err(err) = qmp.screenshot(&dir.join("launcher.png")) {
            eprintln!("tauos-forge: {err}");
        }
        console.ask(open, minute)?;
        if console
            .ask(
                "hyprctl -i 0 layers | grep -q tau-launcher && echo still-$((1+1))",
                minute,
            )?
            .contains("still-2")
        {
            failed.push("the launcher closes".to_string());
        }

        // Numbers, not checks: how much memory the desktop's own programs hold, how busy
        // the shell is while nothing happens, and how long the launcher takes to be there.
        // The machine draws without a graphics card, so they are upper bounds.
        let measures = [
            (
                "memory in MB",
                "for p in tau-shell taud Hyprland; do printf '%s=%s ' $p $(( $(ps -o rss= -C $p | head -n 1) / 1024 )); done; echo",
            ),
            (
                "tau-shell at rest, hundredths of a processor second in 10 s",
                "p=$(pgrep -x tau-shell); a=$(awk '{print $14+$15}' /proc/$p/stat); sleep 10; b=$(awk '{print $14+$15}' /proc/$p/stat); echo ticks=$((b-a))",
            ),
            (
                "launcher on screen after, in ms",
                "a=$(date +%s%N); tau shell open launcher; until hyprctl -i 0 layers | grep -q tau-launcher; do sleep 0.01; done; b=$(date +%s%N); echo ms=$(( (b-a)/1000000 )); tau shell close launcher; sleep 2",
            ),
            (
                "from the kernel to the login screen",
                "systemd-analyze 2>/dev/null | head -n 1",
            ),
        ];
        for (what, command) in measures {
            let answer = console.ask(command, 2 * minute)?;
            let said = answer
                .lines()
                .map(str::trim)
                .find(|line| line.contains('=') && !line.contains("done-"))
                .unwrap_or("");
            println!("measured: {what}: {said}");
        }

        // for whoever reads the log
        for command in [
            "systemctl --failed --no-pager",
            "pgrep -a 'tau|goxlr'",
            "hyprctl -i 0 layers",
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
