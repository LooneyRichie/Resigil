#!/bin/bash
# Script to start RedisAI Docker container if not running, or start it if stopped.
# Usage: ./start_redisai.sh

CONTAINER_NAME="redisai"
IMAGE="redislabs/redisai:latest"
PORT="6380:6379"

# Check if container exists
if docker ps -a --format '{{.Names}}' | grep -Eq "^$CONTAINER_NAME$"; then
    # If exists, check if running
    if [ "$(docker inspect -f '{{.State.Running}}' $CONTAINER_NAME)" = "true" ]; then
        echo "RedisAI container '$CONTAINER_NAME' is already running."
    else
        echo "Starting existing RedisAI container '$CONTAINER_NAME'..."
        docker start $CONTAINER_NAME
    fi
else
    echo "Creating and starting new RedisAI container '$CONTAINER_NAME'..."
    docker run -d --name $CONTAINER_NAME -p $PORT $IMAGE
fi

echo "RedisAI should now be available on port 6380."
