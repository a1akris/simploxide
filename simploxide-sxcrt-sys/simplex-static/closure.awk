# Reads `ghc-pkg dump` output and prints `package<TAB>library-dir<TAB>library` for every Haskell
# library in the dependency closure of the unit `root`.

function store_unit() {
    if (id != "") {
        names[id] = name
        depends[id] = deps
        libraries[id] = libs
        dirs[id] = dir
    }
    id = name = deps = libs = dir = field = ""
}

/^---/ {
    store_unit()
    next
}

{
    value = $0
    if ($0 ~ /^[A-Za-z][A-Za-z0-9-]*:/) {
        field = substr($0, 1, index($0, ":") - 1)
        value = substr($0, index($0, ":") + 1)
    }
    gsub(/^[ \t]+|[ \t]+$/, "", value)

    if (value == "") next
    else if (field == "id") id = value
    else if (field == "name") name = value
    else if (field == "depends") deps = deps " " value
    else if (field == "hs-libraries") libs = libs " " value
    else if (field == "library-dirs" && dir == "") dir = value
}

END {
    store_unit()

    queue[++tail] = root
    seen[root] = 1

    for (head = 1; head <= tail; head++) {
        unit = queue[head]
        if (!(unit in names)) {
            print "closure.awk: " unit " is not in the package databases" > "/dev/stderr"
            exit 1
        }

        count = split(libraries[unit], parts, " ")
        for (i = 1; i <= count; i++)
            if (parts[i] ~ /^HS/) print names[unit] "\t" dirs[unit] "\t" parts[i]

        count = split(depends[unit], parts, " ")
        for (i = 1; i <= count; i++) {
            if (!(parts[i] in seen)) {
                seen[parts[i]] = 1
                queue[++tail] = parts[i]
            }
        }
    }
}
