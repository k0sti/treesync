#!/bin/bash

set -e

echo "=== TreeSync P2P Connection Test ==="
echo

cleanup() {
    echo
    echo "Cleaning up..."
    pkill -f "treesync sync" 2>/dev/null || true
    rm -rf /tmp/treesync_p2p_*
    exit 0
}

trap cleanup INT TERM EXIT

TEST_DIR1="/tmp/treesync_p2p_1_$$"
TEST_DIR2="/tmp/treesync_p2p_2_$$"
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
echo "=== Phase 1: Initialize nodes with same namespace ==="
echo

echo "1. Initializing node 1..."
$BINARY init "$TEST_DIR1" --device-name "test-device-1"

NAMESPACE=$($BINARY invite "$TEST_DIR1" | grep -A3 "Invite Code" | tail -1 | tr -d ' ' | sed 's/ticket_//' | cut -d'_' -f1)
echo "   Namespace: $NAMESPACE"

echo
echo "2. Getting invite code and initializing node 2..."
INVITE_CODE=$($BINARY invite "$TEST_DIR1" | grep -A3 "Invite Code" | tail -1 | tr -d ' ')
echo "   Invite code: $INVITE_CODE"

$BINARY init "$TEST_DIR2" --join "$INVITE_CODE" --device-name "test-device-2" 2>&1 | head -20 || true
echo "   Node 2 initialized with same namespace"

echo
echo "=== Phase 2: Start sync processes ==="
echo

echo "Starting node 1..."
$BINARY sync "$TEST_DIR1" > "$LOG_DIR/node1.log" 2>&1 &
NODE1_PID=$!
echo "  PID: $NODE1_PID"

sleep 2

NODE1_ID=$(grep "Node ID:" "$LOG_DIR/node1.log" | head -1 | awk '{print $4}')
NODE1_PORT=$(grep "Listening on:" "$LOG_DIR/node1.log" | awk -F: '{print $NF}')
echo "  ID: $NODE1_ID"
echo "  Port: $NODE1_PORT"

echo
echo "Starting node 2 with direct connection to node 1..."
$BINARY sync "$TEST_DIR2" --connect "${NODE1_ID}@127.0.0.1:${NODE1_PORT}" > "$LOG_DIR/node2.log" 2>&1 &
NODE2_PID=$!
echo "  PID: $NODE2_PID"

sleep 3

NODE2_ID=$(grep "Node ID:" "$LOG_DIR/node2.log" | head -1 | awk '{print $4}')
echo "  ID: $NODE2_ID"

echo
echo "=== Phase 3: Test file synchronization ==="
echo

sleep 2

echo "Creating test file in node 1..."
echo "Hello from node 1" > "$TEST_DIR1/test1.txt"
echo "  Created: test1.txt"

echo "Waiting for sync..."
sleep 5

echo
echo "Checking node 2..."
if [ -f "$TEST_DIR2/test1.txt" ]; then
    echo "  ✓ test1.txt synced to node 2"
    echo "    Content: $(cat "$TEST_DIR2/test1.txt")"
else
    echo "  ✗ test1.txt NOT found in node 2"
fi

echo
echo "Creating file in node 2..."
echo "Hello from node 2" > "$TEST_DIR2/test2.txt"

sleep 5

echo "Checking node 1..."
if [ -f "$TEST_DIR1/test2.txt" ]; then
    echo "  ✓ test2.txt synced to node 1"
    echo "    Content: $(cat "$TEST_DIR1/test2.txt")"
else
    echo "  ✗ test2.txt NOT found in node 1"
fi

echo
echo "=== Phase 4: Test directory sync ==="
echo

mkdir -p "$TEST_DIR1/documents/important"
echo "Important data" > "$TEST_DIR1/documents/important/data.txt"
echo "  Created: documents/important/data.txt"

sleep 5

if [ -f "$TEST_DIR2/documents/important/data.txt" ]; then
    echo "  ✓ Directory structure synced"
else
    echo "  ✗ Directory structure NOT synced"
fi

echo
echo "=== Test Results ==="
echo

NODE1_FILES=$(find "$TEST_DIR1" -type f -name "*.txt" 2>/dev/null | wc -l)
NODE2_FILES=$(find "$TEST_DIR2" -type f -name "*.txt" 2>/dev/null | wc -l)

echo "Node 1: $NODE1_FILES files"
echo "Node 2: $NODE2_FILES files"

if [ "$NODE1_FILES" -eq "$NODE2_FILES" ] && [ "$NODE1_FILES" -gt 0 ]; then
    echo
    echo "✓ SYNC SUCCESSFUL - Both nodes have the same files"
else
    echo
    echo "✗ SYNC FAILED - File counts don't match"
fi

echo
echo "=== Logs (last 10 lines) ==="
echo

echo "Node 1:"
tail -10 "$LOG_DIR/node1.log" 2>/dev/null | grep -E "(Modified|Synced|Connected)" || echo "  No sync activity"

echo
echo "Node 2:"
tail -10 "$LOG_DIR/node2.log" 2>/dev/null | grep -E "(Modified|Synced|Connected)" || echo "  No sync activity"

kill $NODE1_PID $NODE2_PID 2>/dev/null || true

echo
echo "=== Test Complete ==="
echo
echo "Artifacts at: $TEST_DIR1 $TEST_DIR2 $LOG_DIR"