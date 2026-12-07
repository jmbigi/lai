import re


def parse_duration(s: str) -> int:
    if not s:
        return 0
    total = 0
    pattern = re.compile(r'(\d+)\s*([hms])')
    pos = 0
    for match in pattern.finditer(s):
        if match.start() != pos:
            raise ValueError(f"Malformed input: {s!r}")
        value = int(match.group(1))
        unit = match.group(2)
        if unit == 'h':
            total += value * 3600
        elif unit == 'm':
            total += value * 60
        elif unit == 's':
            total += value
        pos = match.end()
    if pos != len(s):
        raise ValueError(f"Malformed input: {s!r}")
    return total
