#!/usr/bin/env bash
# shellcheck disable=SC2034

iso_name="tauos"
iso_label="TAUOS_$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y%m)"
iso_publisher="TauOS <https://github.com/vxnsin/tauos>"
iso_application="TauOS installer"
iso_version="$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%y.%m)"
install_dir="tauos"
bootmodes=('bios.syslinux' 'uefi.systemd-boot')
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '15' '-b' '1M')
file_permissions=(
  ["/etc/shadow"]="0:0:400"
  ["/etc/gshadow"]="0:0:400"
  ["/etc/sudoers.d"]="0:0:750"
  ["/etc/sudoers.d/live"]="0:0:440"
  ["/home/live/"]="1000:1000:700"
  ["/usr/local/bin/tauos-autoinstall"]="0:0:755"
)
