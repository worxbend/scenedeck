"""Unpack a job-to-job transfer tar that may hold only flat, regular, expected files."""
import tarfile

from scenedeck_release.common import require


def extract_flat(archive_path, directory, allowed):
    """Extract every member into `directory`; each must be a new, nonempty regular file named in `allowed`."""
    directory.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive_path, "r:") as archive:
        members = archive.getmembers()
        names = [member.name for member in members]
        require(len(names) == len(set(names)), "duplicate transfer members")
        require(set(names) <= allowed, "unexpected transfer filename")
        for member in members:
            require(member.isfile() and member.size > 0, "linked, empty or non-file transfer member")
            target = directory / member.name
            require(not target.exists() and not target.is_symlink(), "refuse overwriting transfer target")
        archive.extractall(directory, members=members, filter="data")
