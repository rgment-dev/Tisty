# Its input is a pipe of Tisty's: the first line names the agent, each one after asks for a new count, and its end is Tisty's.
LC_ALL=C
export LC_ALL
mark=$1
ours=$$
tisty=$(/bin/ps -o pgid= -p "$PPID" | /usr/bin/tr -d ' ')

# Each of them as pid/start/group: those already known, what they started, and whoever shares a group with them.
# Asked for `-E`, whoever carries the mark too: the system tells the environment only of programs that are not its own.
counted() {
  /bin/ps $1 -axwwo pid=,ppid=,pgid=,stat=,lstart=,command= | /usr/bin/awk -v agent="$agent" -v known="$known" -v ours="$ours" -v tisty="$tisty" -v mark="$mark" '
    $4 !~ /^Z/ && $3 != ours && index($0, mark) { mine[$1] = 1; group[$3] = 1 }
    $4 !~ /^Z/ { all[++many] = $1; up[$1] = $2; led[$1] = $3; start[$1] = $5 "_" $6 "_" $7 "_" $8 "_" $9 }
    END {
      if (agent in start) { mine[agent] = 1; group[led[agent]] = 1 }
      before = split(known, was, " ")
      for (i = 1; i <= before; i++) {
        split(was[i], one, "/")
        if ((one[1] in start) && start[one[1]] == one[2]) mine[one[1]] = 1
        old[one[3]] = 1
      }
      # A group whose leader is somebody new is another group with the same number.
      for (g in old) if (!(g in start) || (g in mine)) group[g] = 1
      delete group[tisty]
      do {
        more = 0
        for (i = 1; i <= many; i++) {
          p = all[i]
          if (led[p] == ours || (p in mine)) continue
          if ((up[p] in mine) || (led[p] in group)) { mine[p] = 1; more = 1; if (led[p] != tisty) group[led[p]] = 1 }
        }
      } while (more)
      for (p in mine) printf "%s/%s/%s ", p, start[p], led[p]
    }'
}

read -r agent || exit 0
known=
known=$(counted)
agent=
while read -r _; do known=$(counted); done

tries=0
known=$(counted -E)
while [ -n "$known" ] && [ "$tries" -lt 40 ]; do
  for one in $known; do kill -s KILL "${one%%/*}" 2>/dev/null; done
  sleep 0.05
  known=$(counted -E)
  tries=$((tries + 1))
done
[ -z "$known" ]
