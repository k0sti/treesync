#!/bin/bash

set -e

echo "=== TreeSync Direct Connection Test ==="
echo "This script tests sync between two nodes using direct connection"
echo

cleanup() {
    echo
    echo "Cleaning up..."
    pkill -f "treesync sync" 2>/dev/null || true
    rm -rf /tmp/treesync_direct_*
    exit 0
}

trap cleanup INT TERM EXIT

TEST_DIR1="/tmp/treesync_direct_1_$$"
TEST_DIR2="/tmp/treesync_direct_2_$$"
LOG_DIR="/tmp/treesync_logs_$$"

mkdir -p "$TEST_DIR1" "$TEST_DIR2" "$LOG_DIR"

echo "Test directories:"
echo "  Node 1: $TEST_DIR1"
echo "  Node 2: $TEST_DIR2"
echo

echo "Building treesync..."
cargo build --release 2>&1 | tail -5
BINARY="./target/release/treesync"

echo
echo "=== Setting up nodes with shared namespace ==="
echo

echo "1. Initializing node 1..."
$BINARY init "$TEST_DIR1" --device-name "test-device-1"

echo
echo "2. Getting invite code for shared namespace..."
INVITE_CODE=$($BINARY invite "$TEST_DIR1" | grep -A3 "Invite Code" | tail -1 | tr -d ' ')
echo "   Invite code: $INVITE_CODE"

echo
echo "3. Initializing node 2 with same namespace..."
$BINARY init "$TEST_DIR2" --join "$INVITE_CODE" --device-name "test-device-2" 2>&1 | head -15 || true

echo
echo "=== Starting Sync Processes ==="
echo

echo "Starting node 1 sync process..."
$BINARY sync "$TEST_DIR1" > "$LOG_DIR/node1.log" 2>&1 &
NODE1_PID=$!
echo "  Node 1 PID: $NODE1_PID"

sleep 2

NODE1_INFO=$(grep "Listening on:" "$LOG_DIR/node1.log" 2>/dev/null || echo "Not found")
NODE1_ID=$(grep "Node ID:" "$LOG_DIR/node1.log" 2>/dev/null | awk '{print $4}' || echo "Not found")
echo "  Node 1 Address: $NODE1_INFO"
echo "  Node 1 ID: $NODE1_ID"

echo
echo "Starting node 2 sync process..."
$BINARY sync "$TEST_DIR2" > "$LOG_DIR/node2.log" 2>&1 &
NODE2_PID=$!
echo "  Node 2 PID: $NODE2_PID"

sleep 2

NODE2_INFO=$(grep "Listening on:" "$LOG_DIR/node2.log" 2>/dev/null || echo "Not found")
NODE2_ID=$(grep "Node ID:" "$LOG_DIR/node2.log" 2>/dev/null | awk '{print $4}' || echo "Not found")
echo "  Node 2 Address: $NODE2_INFO"
echo "  Node 2 ID: $NODE2_ID"

echo
echo "=== Testing File Synchronization ==="
echo

sleep 3

echo "Creating test file in node 1..."
echo "Hello from node 1" > "$TEST_DIR1/test1.txt"
echo "  Created: test1.txt"

sleep 2

echo "Checking node 1 activity..."
tail -5 "$LOG_DIR/node1.log"

sleep 5

echo
echo "Checking if file synced to node 2..."
if [ -f "$TEST_DIR2/test1.txt" ]; then
    echo "  ✓ test1.txt synced to node 2"
    echo "    Content: $(cat "$TEST_DIR2/test1.txt")"
else
    echo "  ✗ test1.txt NOT synced to node 2"
    echo "  Note: Without discovery service, nodes cannot find each other automatically"
fi

echo
echo "Creating test file in node 2..."
echo "Hello from node 2" > "$TEST_DIR2/test2.txt"
echo "  Created: test2.txt"

sleep 5

echo
echo "Checking if file synced to node 1..."
if [ -f "$TEST_DIR1/test2.txt" ]; then
    echo "  ✓ test2.txt synced to node 1"
    echo "    Content: $(cat "$TEST_DIR1/test2.txt")"
else
    echo "  ✗ test2.txt NOT synced to node 1"
fi

echo
echo "=== Testing Directory Structure ==="
echo

echo "Creating directory structure in node 1..."
mkdir -p "$TEST_DIR1/subdir/nested"
echo "Nested content" > "$TEST_DIR1/subdir/nested/file.txt"
echo "  Created: subdir/nested/file.txt"

sleep 5

echo "Checking node 2..."
if [ -f "$TEST_DIR2/subdir/nested/file.txt" ]; then
    echo "  ✓ Directory structure synced"
else
    echo "  ✗ Directory structure NOT synced"
fi

echo
echo "=== Final State ==="
echo

echo "Node 1 files:"
find "$TEST_DIR1" -type f -name "*.txt" -o -name "*.toml" | grep -v ".treesync" | head -10

echo
echo "Node 2 files:"
find "$TEST_DIR2" -type f -name "*.txt" -o -name "*.toml" | grep -v ".treesync" | head -10

echo
echo "=== Node Logs (last 10 lines) ==="
echo
echo "Node 1:"
tail -10 "$LOG_DIR/node1.log" 2>/dev/null || echo "  (no output)"

echo
echo "Node 2:"
tail -10 "$LOG_DIR/node2.log" 2>/dev/null || echo "  (no output)"

kill $NODE1_PID $NODE2_PID 2>/dev/null || true

echo
echo "=== Test Complete ==="
echo
echo "Summary: File watching works locally. P2P sync requires:"
echo "  - Manual peer connection with direct addresses, OR"
echo "  - Running discovery/relay service"
echo
echo "Test artifacts at:"
echo "  $TEST_DIR1"
echo "  $TEST_DIR2"
echo "  $LOG_DIR"