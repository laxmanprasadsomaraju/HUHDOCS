#!/bin/bash
# Runs the official gotenberg/gotenberg:8 image rootfs natively via chroot (this sandbox
# cannot unpack Docker layers; see docs/DEPLOYMENT.md). Same binaries, same Chromium.
R=/workspace/cache/gotenberg-rootfs
mountpoint -q $R/proc || sudo mount -t proc proc $R/proc 2>/dev/null
mountpoint -q $R/dev || sudo mount --bind /dev $R/dev 2>/dev/null
mountpoint -q $R/dev/shm || sudo mount -t tmpfs -o mode=1777 tmpfs $R/dev/shm 2>/dev/null
mountpoint -q $R/tmp || sudo mount -t tmpfs tmpfs $R/tmp 2>/dev/null
sudo pkill -f "gotenberg --api-port" 2>/dev/null; sleep 1
sudo env -i PATH=/opt/java/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin TZ=UTC LANG=C.UTF-8 LC_ALL=C.UTF-8 HOME=/home/gotenberg \
 PDFTK_BIN_PATH=/usr/bin/pdftk QPDF_BIN_PATH=/usr/bin/qpdf EXIFTOOL_BIN_PATH=/usr/bin/exiftool PDFCPU_BIN_PATH=/usr/bin/pdfcpu \
 GOTENBERG_VERSIONS_DIR_PATH=/opt/gotenberg/versions CHROMIUM_BIN_PATH=/usr/bin/chromium CHROMIUM_HYPHEN_DATA_DIR_PATH=/opt/gotenberg/chromium-hyphen-data \
 LIBREOFFICE_BIN_PATH=/usr/lib/libreoffice/program/soffice.bin UNOCONVERTER_BIN_PATH=/usr/bin/unoconverter \
 chroot --userspec=1001:1001 $R /bin/sh -c 'cd /home/gotenberg && exec /usr/bin/tini -- gotenberg --api-port=3001 --api-timeout=90s --chromium-auto-start=true --chromium-idle-shutdown-timeout=0 --chromium-start-timeout=90s --chromium-restart-after=0' > /tmp/gotenberg.log 2>&1 &
