# Cross-compiles the Windows DLLs on Linux with llvm-mingw (no MSVC licence needed).
FROM rust@sha256:aab42391a986424e22d6a3ec14f37bc6dd3dacff4d457ca7cccd781e02297cc6

ARG LLVM_MINGW=llvm-mingw-20261202-ucrt-ubuntu-22.04-x86_64
ARG LLVM_MINGW_SHA256=a6e2251b0e80035795726afe6b8f5be7c095826ff28434188ce18c4b82f0802b

RUN apt-get update \
 && apt-get install -y --no-install-recommends curl xz-utils ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && curl -fsSL -o /tmp/m.tar.xz \
      https://github.com/mstorsjo/llvm-mingw/releases/download/20261202/${LLVM_MINGW}.tar.xz \
 && echo "${LLVM_MINGW_SHA256}  /tmp/m.tar.xz" | sha256sum -c - \
 && tar -xJf /tmp/m.tar.xz -C /opt \
 && mv /opt/${LLVM_MINGW} /opt/llvm-mingw \
 && rm /tmp/m.tar.xz \
 && rustup target add x86_64-pc-windows-gnullvm i686-pc-windows-gnullvm

ENV PATH=/opt/llvm-mingw/bin:$PATH \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang \
    CARGO_TARGET_I686_PC_WINDOWS_GNULLVM_LINKER=i686-w64-mingw32-clang
