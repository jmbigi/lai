import re

def parse_duration(s: str) -> int:
    """
    Parse a duration string into total seconds.
    
    Supported formats:
    - '1h30m' -> 5400
    - '90s' -> 90
    - '2h' -> 7200
    - '' -> 0
    
    Raises:
        ValueError: if the input is malformed or contains unknown units
    """
    if not s:
        return 0
    
    # Pattern to match duration components: number followed by unit (h, m, s)
    pattern = re.compile(r'^(\d+[hms])+$')
    if not pattern.match(s):
        raise ValueError(f"Invalid duration format: {s!r}")
    
    total_seconds = 0
    # Find all number+unit pairs
    for match in re.finditer(r'(\d+)([hms])', s):
        value = int(match.group(1))
        unit = match.group(2)
        if unit == 'h':
            total_seconds += value * 3600
        elif unit == 'm':
            total_seconds += value * 60
        elif unit == 's':
            total_seconds += value
        else:
            raise ValueError(f"Unknown time unit: {unit}")
    
    return total_seconds
