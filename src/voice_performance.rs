//! Local, renderer-independent performance intent. Priority is not a complete
//! emotion model; automatic mapping only specifies a delivery for the existing
//! social/normal/alert contexts. Preview overrides are explicit lab controls.
use super::Tone;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Delivery { Neutral, Soft, Happy, Sad, Whisper, Tired, Worried }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum VocalEvent { None, Laugh, Sigh, Gasp }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Performance { pub delivery:Delivery, pub event:VocalEvent }
impl Performance {
    pub fn automatic(tone:Tone)->Self {
        Self { delivery:match tone { Tone::Social=>Delivery::Soft, Tone::Normal=>Delivery::Neutral, Tone::Alert=>Delivery::Worried }, event:VocalEvent::None }
    }
    pub fn preview(name:&str)->Option<Self>{
        use Delivery::*;
        let (delivery,event)=match name{
            "neutral"=>(Neutral,VocalEvent::None),
            "soft"=>(Soft,VocalEvent::None),
            "happy"=>(Happy,VocalEvent::None),
            "sad"=>(Sad,VocalEvent::None),
            "whisper"=>(Whisper,VocalEvent::None),
            "tired"=>(Tired,VocalEvent::None),
            "worried"=>(Worried,VocalEvent::None),
            "laugh"=>(Happy,VocalEvent::Laugh),
            "sigh"=>(Tired,VocalEvent::Sigh),
            "gasp"=>(Worried,VocalEvent::Gasp),
            _=>return None,
        };
        Some(Self{delivery,event})
    }
    pub fn select(tone:Tone,preview:Option<Self>)->Self{
        if tone==Tone::Alert {Self::automatic(tone)}else{preview.unwrap_or_else(||Self::automatic(tone))}
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn normal_does_not_invent_event(){assert_eq!(Performance::automatic(Tone::Normal),Performance{delivery:Delivery::Neutral,event:VocalEvent::None});}
    #[test] fn preview_does_not_override_alert(){assert_eq!(Performance::select(Tone::Alert,Performance::preview("laugh")),Performance::automatic(Tone::Alert));}
    #[test] fn only_explicit_preview(){assert_eq!(Performance::preview("whisper").unwrap().delivery,Delivery::Whisper);assert!(Performance::preview("[shouts]").is_none());}
}
