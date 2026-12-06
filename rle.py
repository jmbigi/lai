def rle_encode(s):
    if not s:
        return []
    result = []
    previous_char = s[0]
    count = 1
    for i in range(1, len(s)):
        if s[i] == previous_char:
            count += 1
        else:
            result.append([previous_char, count])
            previous_char = s[i]
            count = 1
    result.append([previous_char, count])
    return result
