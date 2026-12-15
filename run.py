#!/usr/bin/python3

import json
import os
import shutil
import subprocess
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

# Common EDK2 OVMF firmware locations; the first pair that exists wins.
OVMF_CANDIDATES=[
    ("/usr/local/share/qemu/edk2-x86_64-code.fd","/usr/local/share/qemu/edk2-i386-vars.fd"),
    ("/usr/share/OVMF/OVMF_CODE_4M.fd","/usr/share/OVMF/OVMF_VARS_4M.fd"),
    ("/usr/share/OVMF/OVMF_CODE.fd","/usr/share/OVMF/OVMF_VARS.fd"),
    ("/usr/share/qemu/edk2-x86_64-code.fd","/usr/share/qemu/edk2-i386-vars.fd"),
]

def kvm_usable()->bool:
    # /dev/kvm can exist yet still be inaccessible (e.g. permission denied on GitHub-hosted CI runners).
    try:
        os.close(os.open("/dev/kvm",os.O_RDWR))
        return True
    except OSError:
        return False


def make_result_histogram(results:dict,path:str)->None:
    # Sort decoders by elapsed time; the fastest one ranks first.
    entries=sorted(results["results"].items(),key=lambda kv:kv[1]["elapsed_nanoseconds"])
    names=[name for name,_ in entries]
    ms=[item["elapsed_nanoseconds"]/1e6 for _,item in entries]
    # Medal colors for the top three, steel blue for the rest.
    colors=["#e6b800","#9a9a9a","#b06a32"]+["#4c78a8"]*max(len(entries)-3,0)
    fig,ax=plt.subplots(figsize=(11,5.6))
    bars=ax.bar(names,ms,width=0.6,color=colors,zorder=3)
    ax.set_title("MMIO-Bench Decoder Benchmark\n{:,} generated MMIO instructions (lower is better)".format(results["instruction_count"]))
    ax.set_ylabel("Time (ms)")
    ax.set_ylim(0,max(ms)*1.18)
    ax.grid(axis="y",color="#dddddd")
    ax.set_axisbelow(True)
    ax.tick_params(axis="x",labelrotation=0)
    top=ax.get_ylim()[1]
    for rank,(bar,value) in enumerate(zip(bars,ms),1):
        cx=bar.get_x()+bar.get_width()/2
        # Label the elapsed time above the pillar.
        ax.annotate("{:,.1f}".format(value),(cx,value),xytext=(0,4),textcoords="offset points",ha="center",va="bottom",fontsize=9,color="#333333")
        # Mark the ranking on the pillar; if the pillar is too short, put it above.
        if value>=top*0.1:
            ax.annotate("#{}".format(rank),(cx,value),xytext=(0,-16),textcoords="offset points",ha="center",va="top",fontsize=13,fontweight="bold",color="white")
        else:
            ax.annotate("#{}".format(rank),(cx,value),xytext=(0,20),textcoords="offset points",ha="center",va="bottom",fontsize=13,fontweight="bold",color="#222222")
    fig.tight_layout()
    fig.savefig(path)
    plt.close(fig)

if __name__=="__main__":
    code_fd,vars_fd=next(((code,vars_tpl) for code,vars_tpl in OVMF_CANDIDATES if os.path.exists(code) and os.path.exists(vars_tpl)),OVMF_CANDIDATES[0])
    # KVM is not always available (e.g. GitHub-hosted CI runners); fall back to the TCG emulator.
    if kvm_usable():
        print("Using KVM hardware acceleration.")
        machine="q35,accel=kvm,smm=off"
        cpu="host,hypervisor=off"
    else:
        print("/dev/kvm unusable; falling back to TCG emulation (the run will take much longer).")
        machine="q35,accel=tcg,smm=off"
        cpu="max,hypervisor=off"
    if not os.path.exists("edk2-i386-vars.fd"):
        shutil.copyfile(vars_fd,"./edk2-i386-vars.fd")
    subprocess.call([
        "qemu-system-x86_64",
        "-machine",machine,
        "-drive","format=raw,file={},if=pflash,unit=0,readonly=on".format(code_fd),
        "-drive","format=raw,file=edk2-i386-vars.fd,if=pflash,unit=1,readonly=off",
        "-drive","format=raw,file=bench.img",
        "-cpu",cpu,
        "-m","2G",
        "-nographic"
    ])
    # Never block on interactive prompts when extracting the result.
    if subprocess.call(["mcopy","-i","bench.img","-o","::/result.json","result.json"],stdin=subprocess.DEVNULL)==0:
        with open("result.json","r") as f:
            results=json.load(f)
        print("Benchmark results extracted from bench.img:")
        print(json.dumps(results,indent=2))
        make_result_histogram(results,"result.svg")
        print("Histogram stored in result.svg.")
    else:
        print("Failed to extract result.json from bench.img!")
        sys.exit(1)
