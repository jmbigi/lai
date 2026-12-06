def rle_encode(s):
    if not s:
        return []
    current_char = s[0]
    count = 1
    result = []
    for i in range(1, len(s)):
        if s[i] != current_char:
            result.append([current_char, count])
            current_char = s[i]
            count = 1
        else:
            count += 1
    result.append([current_char, count])
    return result
