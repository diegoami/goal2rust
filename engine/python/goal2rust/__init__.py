"""goal2rust: a Rust machine behind goal2-archaeology's per-event Match API."""
from .machine import _use_port_backend, install
from original_match import Match as _KitMatch


class Match(_KitMatch):
    """The kit's advance/events, answer, save/load API, using Rust by default."""
    def __init__(self, *args, engine='port', port_backend='rust', **kwargs):
        if engine != 'port':
            super().__init__(*args, engine=engine, **kwargs)
            return
        with _use_port_backend(port_backend):
            super().__init__(*args, engine=engine, **kwargs)

    @classmethod
    def load(cls, data, *, port_backend=None):
        # A replay loads its origin through cls.load() without a backend argument.
        with _use_port_backend(port_backend):
            return super().load(data)

__all__ = ['Match', 'install']
