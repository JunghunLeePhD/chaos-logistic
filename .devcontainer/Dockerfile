# .devcontainer/Dockerfile

FROM mcr.microsoft.com/devcontainers/rust:1-bookworm

# Install FFmpeg (for video encoding) and Linux GUI/OpenGL runtime & dev libraries for eframe/egui
RUN apt-get update && export DEBIAN_FRONTEND=noninteractive \
    && apt-get -y install --no-install-recommends \
        ffmpeg \
        libx11-dev \
        libxkbcommon-dev \
        libwayland-dev \
        libgl1-mesa-dev \
        libegl1-mesa-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /workspace
