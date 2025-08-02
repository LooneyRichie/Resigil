#!/bin/bash
# Start RedisAI and open a split terminal for Think Pad log narration

# Start RedisAI container if needed
./start_redisai.sh

# Wait for RedisAI to be available
sleep 2

# Open a new terminal window with Think Pad log tail
if command -v gnome-terminal &> /dev/null; then
    gnome-terminal -- bash -c "watch -n 1 tail -n 40 think_pad.log; exec bash" || \
    (echo "gnome-terminal failed. Please open a terminal and run: watch -n 1 tail -n 40 think_pad.log")
elif command -v xterm &> /dev/null; then
    xterm -e "watch -n 1 tail -n 40 think_pad.log" &
else
    echo "Please open a new terminal and run: watch -n 1 tail -n 40 think_pad.log"
fi

echo "Launching Resigil CLI (tui_demo)..."
cargo run --bin tui_demo
