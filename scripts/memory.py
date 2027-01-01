"""Refuse small Linux runners even when /proc exposes a larger host."""
from pathlib import Path


def capacity(meminfo, limit):
    physical = int(meminfo.split('MemTotal:')[1].split()[0]) * 1024
    return min(physical, int(limit)) if limit.isdigit() else physical


if __name__ == '__main__':
    limit = Path('/sys/fs/cgroup/memory.max')
    size = capacity(Path('/proc/meminfo').read_text(),
                    limit.read_text().strip() if limit.exists() else 'max')
    print(f'Effective RAM {size / 2**30:.2f} GiB')
    if size < 14 * 2**30:
        raise SystemExit('::error::Requires at least 14 GiB usable RAM. Use a 16 GB or larger Linux VM.')
