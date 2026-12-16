# Sourced by tools/cloud_setup.sh. Extract a handoff bundle without ever leaving a partial file behind.
#
#   extract_bundle ARCHIVE STAGE
#
# ARCHIVE is unpacked into a fresh STAGE directory first; only if tar succeeded is every regular file
# of it copied into the current directory, as a temporary file renamed into place, so that a file is
# there whole or not at all. A file that already exists is kept (the checked-out branch's tracked
# files win). A failed extraction leaves the destination untouched and returns non-zero, and the caller
# writes its completion marker only on success: the next run starts again from the archive, and cannot
# mistake the prefix of a half-written file for a finished one (rereview finding 4).
extract_bundle() {
  local archive=$1 stage=$2 file rel dest tmp
  rm -rf "$stage" && mkdir -p "$stage" || return 1
  if ! tar -xzf "$archive" -C "$stage"; then
    rm -rf "$stage"
    return 1
  fi
  while IFS= read -r -d '' file; do
    rel=${file#"$stage"/}
    dest=./$rel
    [ -e "$dest" ] && continue
    mkdir -p "$(dirname "$dest")" || { rm -rf "$stage"; return 1; }
    tmp="$dest.cloud-part"
    if ! { cp -p "$file" "$tmp" && mv -f "$tmp" "$dest"; }; then
      rm -f "$tmp"
      rm -rf "$stage"
      return 1
    fi
  done < <(find "$stage" -type f -print0)
  rm -rf "$stage"
}
