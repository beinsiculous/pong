#!/usr/bin/env python3
"""Author Countertop Circuit: an original 32-bar D-minor electro-funk score."""
import json
from pathlib import Path

SOURCE_DIRECTORY = Path(__file__).resolve().parent


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n')


def note(pitch, start, length=180, velocity=100):
    return dict(pitch=pitch, start_tick=start, duration_ticks=length, velocity=velocity)


def osc(waveform, frequency=440.0, amplitude=1.0, detune_cents=0.0):
    return dict(
        waveform=waveform,
        start_frequency_hz=frequency,
        end_frequency_hz=frequency,
        amplitude=amplitude,
        detune_cents=detune_cents,
    )


def env(attack, decay, sustain, release=0.04):
    return dict(
        attack_seconds=attack,
        decay_seconds=decay,
        sustain_level=sustain,
        release_seconds=release,
    )


def low_pass(cutoff_hz, envelope_amount, resonance, stages=4, key_tracking_ratio=0.6):
    return dict(
        mode='low_pass',
        cutoff_hz=cutoff_hz,
        envelope_amount=envelope_amount,
        resonance=resonance,
        stages=stages,
        key_tracking=True,
        key_tracking_ratio=key_tracking_ratio,
    )


def synth_patch(name, seed, gain, envelope, **extra):
    patch = dict(
        name=name,
        sample_rate=32000,
        seed=seed,
        gain=gain,
        duration_seconds=0.8,
        pitch_tracking=True,
        envelope=envelope,
    )
    patch.update(extra)
    return patch


def main():
    # Original NanoStudio-derived synthesis specs: keep exact MIDI programs, keys, and timings.
    patch_specs = [
        (
            'rubber_bass',
            0,
            synth_patch(
                'rubber_bass',
                4100,
                0.30,
                env(0.002, 0.18, 0.12, 0.04),
                oscillator_mode='mix',
                oscillators=[osc('saw', 440.0, 1.0)],
                filter=low_pass(950.0, 2.1, 0.58, stages=4, key_tracking_ratio=0.85),
                filter_envelope=env(0.002, 0.15, 0.12, 0.04),
                waveshaper=dict(drive=2.2, contour=0.0, level=0.62),
            ),
        ),
        (
            'neon_lead',
            1,
            synth_patch(
                'neon_lead',
                4101,
                0.22,
                env(0.002, 0.22, 0.20, 0.04),
                oscillator_mode='sync',
                oscillators=[osc('saw', 440.0, 0.88, detune_cents=4.0)],
                sync=dict(ratio=2.15, modulation_octaves=True, dc_block_hz=16.0),
                filter=low_pass(2300.0, 1.3, 0.36, stages=2, key_tracking_ratio=0.55),
                filter_envelope=env(0.003, 0.18, 0.22, 0.04),
                lfo=dict(
                    rate_hz=5.8,
                    destination='pitch',
                    waveform='sine',
                    depth_cents=12.0,
                ),
            ),
        ),
        (
            'glass_chord',
            2,
            synth_patch(
                'glass_chord',
                4102,
                0.22,
                env(0.002, 0.24, 0.08, 0.04),
                oscillator_mode='mix',
                oscillators=[
                    osc('triangle', 440.0, 0.72),
                    osc('pulse30', 440.0, 0.36, detune_cents=-5.0),
                    osc('sine3', 440.0, 0.32, detune_cents=5.0),
                ],
                filter=low_pass(2500.0, 1.0, 0.22, stages=4, key_tracking_ratio=0.5),
            ),
        ),
        (
            'contact',
            56,
            synth_patch(
                'contact',
                4103,
                0.85,
                env(0.001, 0.085, 0.0, 0.04),
                oscillator_mode='ring2',
                oscillators=[
                    osc('fm_crystal', 440.0, 0.88),
                    osc('pulse30', 440.0, 0.80, detune_cents=700.0),
                ],
                filter=low_pass(3200.0, 1.3, 0.30, stages=4, key_tracking_ratio=0.6),
                aux_envelope=dict(
                    envelope=env(0.004, 0.06, 0.0, 0.04),
                    pitch_depth_cents=260.0,
                ),
                waveshaper=dict(drive=1.8, contour=0.0, level=0.82),
            ),
        ),
        (
            'goal',
            47,
            synth_patch(
                'goal',
                4104,
                0.88,
                env(0.001, 0.16, 0.0, 0.04),
                oscillator_mode='sync',
                oscillators=[osc('square', 110.0, 0.95)],
                sync=dict(ratio=1.45, modulation_octaves=True, dc_block_hz=10.0),
                filter=low_pass(1100.0, 1.6, 0.34, stages=4, key_tracking_ratio=0.7),
                aux_envelope=dict(
                    envelope=env(0.002, 0.13, 0.0, 0.04),
                    pitch_depth_cents=-360.0,
                ),
                waveshaper=dict(drive=2.2, contour=0.0, level=0.72),
            ),
        ),
        (
            'movement',
            57,
            synth_patch(
                'movement',
                4108,
                0.32,
                env(0.001, 0.036, 0.0, 0.04),
                oscillator_mode='mix',
                oscillators=[
                    osc('triangle', 440.0, 0.80),
                    osc('fm_crystal', 880.0, 0.24),
                ],
                filter=low_pass(2200.0, 0.8, 0.18, stages=2, key_tracking_ratio=0.5),
            ),
        ),
    ]

    for name, _, patch in patch_specs:
        save(SOURCE_DIRECTORY / 'patches' / f'{name}.json', patch)

    drum_specs = {
        'kick': ('maxwell', 36, 0.76, 0.12, 0.12),
        'snare': ('maxwell', 37, 0.52, 0.10, 0.08),
        'hat': ('chiptune', 40, 0.24, 0.06, 0.05),
    }

    specifications = [
        ('rubber_bass', 0, True),
        ('neon_lead', 1, True),
        ('glass_chord', 2, True),
        ('contact', 56, True),
        ('goal', 47, True),
        ('kick', 0, False),
        ('snare', 0, False),
        ('hat', 0, False),
        ('movement', 57, True),
    ]
    instruments = []
    for name, program, pitched in specifications:
        if pitched:
            instruments.append(
                dict(
                    name=name,
                    source=dict(type='synth', patch=f'patches/{name}.json'),
                    midi_program=program,
                    gain=1.0,
                    pan=0.0,
                )
            )
        else:
            kit_name, base_note, gain, _, _ = drum_specs[name]
            instruments.append(
                dict(
                    name=name,
                    source=dict(type='drum_kit', kit=kit_name, base_note=base_note),
                    midi_program=program,
                    gain=gain,
                    pan=0.0,
                )
            )

    tracks = [dict(name=name, instrument=index, notes=[]) for name, index in
              [('Bass', 0), ('Lead', 1), ('Chords', 2), ('Kick', 5), ('Snare', 6), ('Hat', 7),
               ('melody', 3), ('jam', 3), ('movement', 8)]]
    # Each four-bar sentence has a distinct rhythm and a returning D-A-F signature.
    hooks = [
        [(0,74),(360,77),(720,81),(1080,77),(1440,74),(1680,81)],
        [(120,74),(480,72),(840,69),(1320,72),(1560,74)],
        [(0,77),(240,81),(600,84),(960,81),(1320,77),(1680,74)],
        [(0,72),(360,69),(720,74),(1200,77),(1560,74)],
        [(0,86),(360,81),(600,77),(1080,81),(1440,84)],
        [(120,81),(480,77),(840,74),(1200,72),(1680,74)],
        [(0,77),(480,74),(720,69),(1080,72),(1440,77)],
        [(0,81),(240,77),(720,74),(1080,72),(1440,69),(1680,74)],
    ]
    for bar in range(32):
        start = bar * 1920
        breakdown = 16 <= bar < 24
        for offset, pitch in [(0,38),(360,38),(720,45),(960,38),(1320,50),(1680,45)]:
            if not breakdown or offset in (0,720,1320):
                tracks[0]['notes'].append(note(pitch,start+offset,150,112 if offset==0 else 92))
        hook = hooks[bar % 4 if bar < 8 or bar >= 24 else 4 + bar % 4]
        if not breakdown or bar % 2 == 1:
            for position, (offset, pitch) in enumerate(hook):
                tracks[1]['notes'].append(note(pitch,start+offset,180 if position%2==0 else 120,100 if bar>=24 else 88))
        for offset in ([240,1200] if breakdown else [240,840,1200,1800]):
            for pitch in ([62,65,69] if bar%4<2 else [62,69,72]):
                tracks[2]['notes'].append(note(pitch,start+offset,120,65 if breakdown else 80))
        for offset in ([0,960] if breakdown else [0,720,960,1560]):
            tracks[3]['notes'].append(note(36,start+offset,120,118 if offset%960==0 else 92))
        for offset in [480,1440]:
            tracks[4]['notes'].append(note(38,start+offset,100,112))
        for step in range(8):
            if not breakdown or step%2:
                tracks[5]['notes'].append(note(42,start+step*240,60,76 if step%2 else 52))
        if bar%8==7:
            for offset in [1500,1620,1740,1860]:
                tracks[4]['notes'].append(note(38,start+offset,50,65+(offset-1500)//12))
    # The ending is a real short note, not a timing-only event.
    tracks[0]['notes'].append(note(38,61320,120,110))
    for index, pitch in enumerate([74,81,77,74,69,72,74,77]):
        tracks[6]['notes'].append(note(pitch,index*240,70,95))
    for index, pitch in enumerate([74,77,81,77]):
        tracks[7]['notes'].append(note(pitch,index*240,65,80))
    for index, pitch in enumerate([74,77,81,72]):
        tracks[8]['notes'].append(note(pitch,index*240,40,72))
    project = dict(format='midi-evil-project',version=2,name='Countertop Circuit',tempo_bpm=128,
                   beats_per_bar=4,beat_unit=4,ticks_per_quarter=480,sample_rate=32000,
                   master_gain=0.8,instruments=instruments,tracks=tracks)
    (SOURCE_DIRECTORY/'countertop.evil').write_text(json.dumps(project, separators=(',', ':')) + '\n')
    presets = []
    renders = []
    for index, (name, program, pitched) in enumerate(specifications):
        keys = sorted({entry['pitch'] for track in tracks if track['instrument']==index for entry in track['notes']})
        if index==4:
            keys = sorted({entry['pitch'] for entry in tracks[6]['notes']})
        zones = []
        for key in keys:
            filename=f'rendered/{name}_{key}.wav'
            renders.append(dict(instrument=index,key=key,ticks=480,wav=filename))
            if pitched:
                longest_note_seconds = 0.24
                release_seconds = 0.04
            else:
                _, _, _, longest_note_seconds, release_seconds = drum_specs[name]
            zones.append(dict(wav=filename,keys=[key,key],root=key,
                              release_seconds=release_seconds,
                              longest_note_seconds=longest_note_seconds))
        if pitched:
            presets.append(dict(name=name,bank=0,program=program,zones=zones))
        else:
            percussion=next((preset for preset in presets if preset['bank']==128),None)
            if percussion is None:
                percussion=dict(name='Circuit drums',bank=128,program=0,zones=[])
                presets.append(percussion)
            percussion['zones'].extend(zones)
    save(SOURCE_DIRECTORY/'bank.json',dict(version=1,name='Countertop Circuit',copyright='Original AI synthesis; Be Insiculous; CC0-1.0',presets=presets))
    save(SOURCE_DIRECTORY/'render.json',dict(seed=4100,sample_rate=32000,velocity=127,gain=0.8,
                              backing_pitch_classes=[0,2,5,9],cue_pitch_classes=[0,2,5,9],renders=renders))


if __name__=='__main__':
    main()
