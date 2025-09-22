#!/bin/bash

set -e

echo "=== TreeSync Integration Test Script ==="
echo

cleanup() {
    echo
    echo "Cleaning up..."
    pkill -f "treesync sync" 2>/dev/null || true
    rm -rf /tmp/treesync_test_*
    exit 0
}

trap cleanup INT TERM EXIT

TEST_DIR1="/tmp/treesync_test_1_$$"
TEST_DIR2="/tmp/treesync_test_2_$$"
LOG_DIR="/tmp/treesync_logs_$$"

mkdir -p "$TEST_DIR1" "$TEST_DIR2" "$LOG_DIR"

echo "Test directories:"
echo "  Node 1: $TEST_DIR1"
echo "  Node 2: $TEST_DIR2"
echo

echo "Building treesync..."
cargo build --release 2>&1 | tail -5
BINARY="./target/release/treesync"

if [ ! -f "$BINARY" ]; then
    echo "Error: Binary not found at $BINARY"
    exit 1
fi

echo
echo "=== Test 1: Basic Setup and Connection ==="
echo

echo "1. Initializing node 1..."
$BINARY init "$TEST_DIR1" --device-name "test-device-1"

echo
echo "2. Getting invite code..."
INVITE_CODE=$($BINARY invite "$TEST_DIR1" | grep -A3 "Invite Code" | tail -1 | tr -d ' ')
echo "   Invite code: $INVITE_CODE"

echo
echo "3. Initializing node 2 with invite code..."
$BINARY init "$TEST_DIR2" --join "$INVITE_CODE" --device-name "test-device-2"

echo
echo "=== Test 2: File Synchronization ==="
echo

echo "Starting sync processes in background..."
$BINARY sync "$TEST_DIR1" > "$LOG_DIR/node1.log" 2>&1 &
NODE1_PID=$!
echo "  Node 1 PID: $NODE1_PID"

sleep 2

$BINARY sync "$TEST_DIR2" > "$LOG_DIR/node2.log" 2>&1 &
NODE2_PID=$!
echo "  Node 2 PID: $NODE2_PID"

sleep 3

echo
echo "Creating test files in node 1..."
echo "Hello from node 1" > "$TEST_DIR1/test1.txt"
mkdir -p "$TEST_DIR1/subdir"
echo "Nested content" > "$TEST_DIR1/subdir/nested.txt"

echo "  Created: test1.txt, subdir/nested.txt"
echo "  Waiting for sync..."
sleep 5

echo
echo "Checking files in node 2..."
if [ -f "$TEST_DIR2/test1.txt" ]; then
    echo "  ✓ test1.txt synced"
    echo "    Content: $(cat "$TEST_DIR2/test1.txt")"
else
    echo "  ✗ test1.txt NOT synced"
fi

if [ -f "$TEST_DIR2/subdir/nested.txt" ]; then
    echo "  ✓ subdir/nested.txt synced"
    echo "    Content: $(cat "$TEST_DIR2/subdir/nested.txt")"
else
    echo "  ✗ subdir/nested.txt NOT synced"
fi

echo
echo "Creating test file in node 2..."
echo "Hello from node 2" > "$TEST_DIR2/test2.txt"
echo "  Created: test2.txt"
echo "  Waiting for sync..."
sleep 5

echo
echo "Checking file in node 1..."
if [ -f "$TEST_DIR1/test2.txt" ]; then
    echo "  ✓ test2.txt synced"
    echo "    Content: $(cat "$TEST_DIR1/test2.txt")"
else
    echo "  ✗ test2.txt NOT synced"
fi

echo
echo "=== Test 3: File Updates ==="
echo

echo "Updating test1.txt in node 1..."
echo "Updated content from node 1" > "$TEST_DIR1/test1.txt"
echo "  Waiting for sync..."
sleep 5

echo "Checking update in node 2..."
if grep -q "Updated content" "$TEST_DIR2/test1.txt" 2>/dev/null; then
    echo "  ✓ Update synced"
    echo "    Content: $(cat "$TEST_DIR2/test1.txt")"
else
    echo "  ✗ Update NOT synced"
fi

echo
echo "=== Test Summary ==="
echo

echo "Node 1 files:"
ls -la "$TEST_DIR1"

echo
echo "Node 2 files:"
ls -la "$TEST_DIR2"

echo
echo "=== Process Logs (last 10 lines) ==="
echo
echo "Node 1 log:"
tail -10 "$LOG_DIR/node1.log" 2>/dev/null || echo "  (no output)"
echo
echo "Node 2 log:"
tail -10 "$LOG_DIR/node2.log" 2>/dev/null || echo "  (no output)"

kill $NODE1_PID $NODE2_PID 2>/dev/null || true

echo
echo "=== Tests Complete ==="
echo
echo "Test artifacts preserved at:"
echo "  $TEST_DIR1"
echo "  $TEST_DIR2"
echo "  $LOG_DIR"
echo
echo "To clean up manually: rm -rf /tmp/treesync_test_* /tmp/treesync_logs_*"