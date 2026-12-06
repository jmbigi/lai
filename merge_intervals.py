def merge_intervals(intervals):
    if not intervals:
        return []
    sorted_intervals = sorted(intervals, key=lambda x: x[0])
    result = [sorted_intervals[0]]
    for current in sorted_intervals[1:]
        last = result[-1]
        if current[0] <= last[1]:
            new_end = max(last[1], current[1])
            last[1] = new_end
        else:
            result.append(current)
    return result