#!/bin/bash
# install_and_start.sh - Installs all dependencies for Resigil and starts the app

set -e

# 1. Install Rust (if not installed)
if ! command -v cargo &> /dev/null; then
    echo "Rust not found. Installing Rust..."
    curl https://sh.rustup.rs -sSf | sh -s -- -y
    source $HOME/.cargo/env
else
    echo "Rust is already installed."
fi

# 2. Install Python 3 (if not installed)
if ! command -v python3 &> /dev/null; then
    echo "Python3 not found. Please install Python3 manually."
    exit 1
else
    echo "Python3 is already installed."
fi

# 3. Install redis-py (Python Redis client)
if ! python3 -c "import redis" &> /dev/null; then
    echo "Installing redis-py..."
    python3 -m pip install --user redis
else
    echo "redis-py is already installed."
fi

# 4. Install Docker (if not installed)
if ! command -v docker &> /dev/null; then
    echo "Docker not found. Please install Docker manually."
    exit 1
else
    echo "Docker is already installed."
fi

# 5. Build Rust project
cargo build --release

# 6. Start RedisAI Docker container
./start_redisai.sh

# 7. Start Resigil CLI
./startup.sh

echo "Resigil is now running!"
