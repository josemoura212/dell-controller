#!/bin/bash
# uso: carga.sh <segundos> <gpu 0|1> <nucleos>
T=$1
if [ "$2" = 1 ]; then __NV_PRIME_RENDER_OFFLOAD=1 VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.json timeout "$T" ffmpeg -v error -nostdin -init_hw_device vulkan=v -filter_hw_device v -f lavfi -i testsrc2=s=2560x1440:r=240 -vf "format=yuv420p,hwupload,nlmeans_vulkan=s=5:p=7:r=21" -f null - & fi
for ((i=0;i<$3;i++)); do timeout "$T" sh -c 'while :; do :; done' & done
wait
