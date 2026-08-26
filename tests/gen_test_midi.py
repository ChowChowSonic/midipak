#!/usr/bin/env python3
"""Generate a simple test MIDI file for testing midipak."""
import struct

def write_var_len(value):
    """Write a MIDI variable-length quantity."""
    result = []
    result.append(value & 0x7F)
    value >>= 7
    while value:
        result.append((value & 0x7F) | 0x80)
        value >>= 7
    return bytes(reversed(result))

def make_midi():
    """Create a simple MIDI file with a C major scale on piano."""
    # Header: MThd, length 6, format 0, 1 track, 480 ticks/beat
    header = b'MThd' + struct.pack('>IHHH', 6, 0, 1, 480)

    # Track events
    events = bytearray()

    # Tempo: 120 BPM = 500000 us/beat
    events += write_var_len(0)  # delta
    events += b'\xFF\x51\x03'  # meta: tempo
    events += struct.pack('>I', 500000)[1:]  # 3 bytes

    # Time signature: 4/4
    events += write_var_len(0)
    events += b'\xFF\x58\x04'
    events += b'\x04\x02\x18\x08'

    # Track name: "Piano"
    name = b'Piano'
    events += write_var_len(0)
    events += b'\xFF\x03'
    events += write_var_len(len(name))
    events += name

    # Program change: channel 0, program 0 (Acoustic Grand Piano)
    events += write_var_len(0)
    events += bytes([0xC0, 0])

    # C major scale: C4=60, D4=62, E4=64, F4=65, G4=67, A4=69, B4=71, C5=72
    scale = [60, 62, 64, 65, 67, 69, 71, 72]
    ticks_per_beat = 480
    note_duration = ticks_per_beat // 2  # eighth notes

    current_tick = 0
    for pitch in scale:
        # Note on
        events += write_var_len(current_tick)
        events += bytes([0x90, pitch, 100])  # note on, vel=100
        current_tick = 0

        # Note off after note_duration
        events += write_var_len(note_duration)
        events += bytes([0x80, pitch, 0])  # note off
        current_tick = ticks_per_beat - note_duration

    # End of track
    events += write_var_len(0)
    events += b'\xFF\x2F\x00'

    # Track chunk
    track = b'MTrk' + struct.pack('>I', len(events)) + bytes(events)

    return header + track

if __name__ == '__main__':
    midi_data = make_midi()
    with open('test_scale.mid', 'wb') as f:
        f.write(midi_data)
    print(f'Wrote test_scale.mid ({len(midi_data)} bytes)')
