#!/usr/bin/python3

import os
import shutil
import subprocess

if __name__=="__main__":
    if not os.path.exists("edk2-i386-vars.fd"):
        shutil.copyfile("/usr/local/share/qemu/edk2-i386-vars.fd","./edk2-i386-vars.fd")
    subprocess.call([
        "qemu-system-x86_64",
        "-machine","q35,accel=kvm,smm=off",
        "-drive","format=raw,file=/usr/local/share/qemu/edk2-x86_64-code.fd,if=pflash,unit=0,readonly=on",
        "-drive","format=raw,file=edk2-i386-vars.fd,if=pflash,unit=1,readonly=off",
        "-drive","format=raw,file=bench.img",
        "-cpu","host,hypervisor=off",
        "-m","2G",
        "-nographic"
    ])