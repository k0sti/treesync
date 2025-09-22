#!/bin/bash

set -e

echo "=== TreeSync Local Testing Script ==="
echo "This script tests sync between two local nodes without discovery service"
echo

cleanup() {
    echo
    echo "Cleaning up..."
    pkill -f "treesync sync" 2>/dev/null || true
    exit 0
}

trap cleanup INT TERM EXIT

TEST_DIR1="/tmp/treesync_local_1_$$"
TEST_DIR2="/tmp/treesync_local_2_$$"

mkdir -p "$TEST_DIR1" "$TEST_DIR2"

echo "Test directories:"
echo "  Node 1: $TEST_DIR1"
echo "  Node 2: $TEST_DIR2"
echo

echo "Building treesync..."
cargo build --release
BINARY="./target/release/treesync"

echo
echo "=== Initializing Two Separate Sync Groups ==="
echo

echo "1. Initializing node 1..."
$BINARY init "$TEST_DIR1" --device-name "test-device-1"

echo
echo "2. Initializing node 2..."
$BINARY init "$TEST_DIR2" --device-name "test-device-2"

echo
echo "=== Starting Sync Processes ==="
echo

echo "Starting node 1 sync process..."
$BINARY sync "$TEST_DIR1" &
NODE1_PID=$!
echo "  Node 1 PID: $NODE1_PID"

sleep 2

echo "Starting node 2 sync process..."
$BINARY sync "$TEST_DIR2" &
NODE2_PID=$!
echo "  Node 2 PID: $NODE2_PID"

sleep 3

echo
echo "=== Testing File Operations Within Each Node ==="
echo

echo "Creating test files in node 1..."
echo "Content from node 1" > "$TEST_DIR1/test1.txt"
mkdir -p "$TEST_DIR1/subdir"
echo "Nested content" > "$TEST_DIR1/subdir/nested.txt"

echo "  Created files in $TEST_DIR1:"
ls -la "$TEST_DIR1"

sleep 2

echo
echo "Creating test files in node 2..."
echo "Content from node 2" > "$TEST_DIR2/test2.txt"
mkdir -p "$TEST_DIR2/another"
echo "Another nested" > "$TEST_DIR2/another/file.txt"

echo "  Created files in $TEST_DIR2:"
ls -la "$TEST_DIR2"

echo
echo "=== Testing File Watching ==="
echo

sleep 3

echo "Updating file in node 1..."
echo "Updated content" > "$TEST_DIR1/test1.txt"
echo "  test1.txt updated"

sleep 2

echo "Creating new file in node 1..."
echo "New file content" > "$TEST_DIR1/new_file.txt"
echo "  new_file.txt created"

sleep 2

echo
echo "=== Final State ==="
echo

echo "Node 1 contents:"
find "$TEST_DIR1" -type f -exec echo "  {}" \; -exec head -1 {} \;

echo
echo "Node 2 contents:"
find "$TEST_DIR2" -type f -exec echo "  {}" \; -exec head -1 {} \;

kill $NODE1_PID $NODE2_PID 2>/dev/null || true

echo
echo "=== Local Test Complete ==="
echo
echo "Note: This test verifies file watching and local operations."
echo "Cross-node sync requires proper peer discovery setup."
echo
echo "Test artifacts preserved at:"
echo "  $TEST_DIR1"
echo "  $TEST_DIR2"