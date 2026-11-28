# The installer's window, on the first console. `tauos.console` on the kernel command
# line keeps the console, and so does a machine Hyprland cannot draw on: it then ends,
# and the lines below it say how to go on.
if [ -z "$WAYLAND_DISPLAY" ] && [ "$(tty)" = /dev/tty1 ] &&
    ! grep -qE 'tauos\.(console|autoinstall)' /proc/cmdline; then
    start-hyprland > /tmp/hyprland.log 2>&1
    echo "  The window did not start or was closed. /tmp/hyprland.log says why."
fi
