#!/bin/bash

echo "=== Simple Connection Workflow ==="
echo

# Clean up
rm -rf test1 test2

# Set up node 1
echo "Setting up node 1..."
mkdir test1
target/release/treesync init test1 --device-name "node1"
echo

# Get invite for namespace sharing
INVITE=$(target/release/treesync invite test1 | grep "ticket_" | head -1 | tr -d ' ')

# Start node 1 and capture connection info
echo "Starting node 1..."
target/release/treesync sync test1 > node1.log 2>&1 &
NODE1_PID=$!
sleep 2

# Extract connection info from log
NODE1_ID=$(grep "Node ID:" node1.log | head -1 | awk '{print $4}')
NODE1_PORT=$(grep "Listening on:" node1.log | awk -F: '{print $NF}')
echo "Node 1 ID: $NODE1_ID"
echo "Node 1 Port: $NODE1_PORT"
echo

# Set up node 2 with same namespace
echo "Setting up node 2..."
mkdir test2
target/release/treesync init test2 --join "$INVITE" --device-name "node2" 2>&1 | head -20
echo

# Start node 2 with direct connection to node 1
echo "Starting node 2 with direct connection..."
target/release/treesync sync test2 --connect "${NODE1_ID}@127.0.0.1:${NODE1_PORT}" > node2.log 2>&1 &
NODE2_PID=$!
sleep 3

# Check connection
if grep -q "Connected to peer" node2.log; then
    echo "✓ Nodes connected successfully"
else
    echo "✗ Connection failed"
fi
echo

# Test file sync
echo "Creating test file in node 1..."
echo "Hello from node 1" > test1/file1.txt
sleep 5

if [ -f "test2/file1.txt" ]; then
    echo "✓ File synced to node 2"
    echo "  Content: $(cat test2/file1.txt)"
else
    echo "✗ File NOT synced to node 2"
fi
echo

echo "Creating test file in node 2..."
echo "Hello from node 2" > test2/file2.txt
sleep 5

if [ -f "test1/file2.txt" ]; then
    echo "✓ File synced to node 1"
    echo "  Content: $(cat test1/file2.txt)"
else
    echo "✗ File NOT synced to node 1"
fi

# Show file listings
echo
echo "Final state:"
echo "Node 1 files:"
ls -la test1/*.txt 2>/dev/null | awk '{print "  " $NF}'
echo "Node 2 files:"
ls -la test2/*.txt 2>/dev/null | awk '{print "  " $NF}'

# Clean up
kill $NODE1_PID $NODE2_PID 2>/dev/null
rm -f node1.log node2.log
echo
echo "Test complete!"