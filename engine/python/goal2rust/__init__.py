"""goal2rust: a Rust machine behind goal2-archaeology's per-event Match API."""
from .machine import _use_port_backend, install
from original_match import Match as _KitMatch


def _check_port_machine(match, expected):
    if not isinstance(match.m, expected):
        actual = type(match.m)
        raise RuntimeError(
            f'The pinned original_match kit selected {actual.__module__}.{actual.__name__}. '
            f'Expected {expected.__module__}.{expected.__name__}.'
        )


class Match(_KitMatch):
    """The kit's advance/events, answer, save/load API, using Rust by default."""
    def __init__(self, *args, engine='port', port_backend=None, **kwargs):
        if engine != 'port':
            if port_backend is not None:
                raise ValueError('port_backend is only available with engine="port"')
            super().__init__(*args, engine=engine, **kwargs)
            return
        with _use_port_backend('rust' if port_backend is None else port_backend) as expected:
            super().__init__(*args, engine=engine, **kwargs)
            _check_port_machine(self, expected)

    @classmethod
    def load(cls, data, *, port_backend=None):
        # A replay loads its origin through cls.load() without a backend argument.
        with _use_port_backend(port_backend) as expected:
            match = super().load(data)
            if match.engine == 'port':
                _check_port_machine(match, expected)
            return match

__all__ = ['Match', 'install']
