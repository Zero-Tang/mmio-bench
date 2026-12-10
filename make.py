#!/usr/bin/python3

import os
import subprocess
import time

def exit_on_err(cmd:list[str], env=None):
    code=subprocess.call(cmd,env=env)
    if code:
        print("Command {} failed with code {}!".format(cmd,code))
        exit(code)

if __name__=="__main__":
    t1=time.time()
    build_env=os.environ.copy()
    build_env["DISTORM_CC"]="clang-cl"
    build_env["BDDISASM_CC"]="clang-cl"
    build_env["CAPSTONE_CC"]="clang-cl"
    build_env["XED_CC"]="clang-cl"
    build_env["XED_AR"]="llvm-ar"
    build_env["XED_PYTHON"]="python" if os.name=="nt" else "python3"
    exit_on_err(["cargo","build","--target","x86_64-unknown-uefi","--release",
                 "--package","mmio-bench",
                 "--package","bench-yaxpeax",
                 "--package","bench-iced-x86",
                 "--package","bench-fadec",
                 "--package","bench-zydis",
                 "--package","bench-distorm",
                 "--package","bench-bddisasm",
                 "--package","bench-capstone",
                 "--package","bench-xed"
                 ], env=build_env)
    buff=b'\0'*1024
    file_name="bench.img"
    img_size_kb=16384
    with open(file_name,"wb") as f:
        for _ in range(img_size_kb):
            f.write(buff)
    out_dir=os.path.join("target","x86_64-unknown-uefi","release")
    exit_on_err(["mformat","-i",file_name,"-v","MMIO-BENCH","-T",str(img_size_kb*2),"::"])
    exit_on_err(["mmd","-i",file_name,"::/EFI"])
    exit_on_err(["mmd","-i",file_name,"::/EFI/BOOT"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"mmio-bench.efi"),"::/EFI/BOOT/bootx64.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-yaxpeax.efi"),"::/yaxpeax.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-iced-x86.efi"),"::/iced-x86.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-fadec.efi"),"::/fadec.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-zydis.efi"),"::/zydis.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-distorm.efi"),"::/distorm.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-bddisasm.efi"),"::/bddisasm.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-capstone.efi"),"::/capstone.efi"])
    exit_on_err(["mcopy","-i",file_name,os.path.join(out_dir,"bench-xed.efi"),"::/xed.efi"])
    t2=time.time()
    print("{} seconds elapsed during compilation...".format(t2-t1))
