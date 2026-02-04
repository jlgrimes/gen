#[cfg(test)]
mod tests {
    use std::fs;
    
    #[test]
    fn inspect_cap24() {
        let data = fs::read("/Users/jaredgrimes/Downloads/cap_24.mid").expect("Failed to read");
        
        use midly::{Smf, TrackEventKind, MidiMessage, MetaMessage};
        let smf = Smf::parse(&data).expect("Failed to parse");
        
        println!("\nHeader: {:?}", smf.header);
        println!("Tracks: {}", smf.tracks.len());
        
        for (i, track) in smf.tracks.iter().enumerate() {
            println!("\n=== Track {} ===", i);
            let mut note_count = 0;
            
            for event in track.iter() {
                match event.kind {
                    TrackEventKind::Meta(MetaMessage::TrackName(name)) => {
                        println!("  TrackName: {}", String::from_utf8_lossy(name));
                    }
                    TrackEventKind::Meta(MetaMessage::InstrumentName(name)) => {
                        println!("  InstrumentName: {}", String::from_utf8_lossy(name));
                    }
                    TrackEventKind::Midi { message: MidiMessage::ProgramChange { program }, channel } => {
                        println!("  ProgramChange: ch={}, prog={}", channel, program);
                    }
                    TrackEventKind::Midi { message: MidiMessage::NoteOn { vel, .. }, .. } if vel > 0 => {
                        note_count += 1;
                    }
                    _ => {}
                }
            }
            println!("  Notes: {}", note_count);
        }
    }
}
