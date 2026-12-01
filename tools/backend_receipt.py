"""Backend fields for match receipts, usable in plain Python and Rust workers."""


def backend_identity(machine):
    """Describe the running machine and the native dispatch state it reports."""
    machine_type = type(machine)
    core = getattr(machine, '_core', None)
    return {
        'machine_type': f'{machine_type.__module__}.{machine_type.__name__}',
        'native_enabled': getattr(core, 'native_enabled', None),
        'native_disabled_reason': getattr(core, 'native_disabled_reason', None),
        'native_calls': getattr(core, 'native_calls', {}),
        'bridge_fast_calls': getattr(core, 'bridge_fast_calls', {}),
    }
