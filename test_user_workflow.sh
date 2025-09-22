#!/bin/bash

echo "=== Testing User Workflow ==="
echo

# Clean up
rm -rf test1 test2

# Terminal 1 simulation
echo "Terminal 1: Setting up first node..."
mkdir test1
target/release/treesync init test1
echo

echo "Getting invite code..."
INVITE=$(target/release/treesync invite test1 --host 127.0.0.1 | grep "ticket_" | head -1 | tr -d ' ')
echo "Invite code: $INVITE"
echo

echo "Starting sync on node 1..."
target/release/treesync sync test1 &
NODE1_PID=$!
sleep 2
echo

# Terminal 2 simulation
echo "Terminal 2: Joining with invite code..."
mkdir test2
target/release/treesync init test2 --join "$INVITE"
echo

echo "Starting sync on node 2..."
target/release/treesync sync test2 &
NODE2_PID=$!
sleep 3
echo

# Test file sync
echo "Testing file sync..."
echo "Creating test file in node 1..."
echo "Hello from node 1" > test1/file1.txt
sleep 3

if [ -f "test2/file1.txt" ]; then
    echo "✓ File synced to node 2"
    echo "Content: $(cat test2/file1.txt)"
else
    echo "✗ File NOT synced to node 2"
fi

echo
echo "Creating test file in node 2..."
echo "Hello from node 2" > test2/file2.txt
sleep 3

if [ -f "test1/file2.txt" ]; then
    echo "✓ File synced to node 1"
    echo "Content: $(cat test1/file2.txt)"
else
    echo "✗ File NOT synced to node 1"
fi

# Clean up
kill $NODE1_PID $NODE2_PID 2>/dev/null
echo
echo "Test complete!"