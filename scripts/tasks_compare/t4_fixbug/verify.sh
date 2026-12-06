#!/bin/bash
python3 -m pytest -q test_stats.py 2>&1 | tail -5
python3 -m pytest -q test_stats.py >/dev/null 2>&1
