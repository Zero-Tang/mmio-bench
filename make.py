#!/usr/bin/python3

import subprocess
import time

if __name__=="__main__":
    t1=time.time()
    subprocess.call(["cargo","build","--target","x86_64-unknown-uefi","--release"])
    buff=b'\0'*1024
    file_name="bench.img"
    with open(file_name,"wb") as f:
        for _ in range(1440):
            f.write(buff)
    subprocess.call(["mformat","-i",file_name,"-v","MMIO-BENCH","-T","2880","::"])
    subprocess.call(["mmd","-i",file_name,"::/EFI"])
    subprocess.call(["mmd","-i",file_name,"::/EFI/BOOT"])
    subprocess.call(["mcopy","-i",file_name,"target/x86_64-unknown-uefi/release/mmio-bench.efi","::/EFI/BOOT/bootx64.efi"])
    t2=time.time()
    print("{} seconds elapsed during compilation...".format(t2-t1))
