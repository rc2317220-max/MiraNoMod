//! Fila de fala limitada: prioridade, interrupção urgente, sem duplicatas.
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority { Chatter, Normal, Important, Urgent }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Utterance { pub id: u64, pub text: String, pub priority: Priority }

#[derive(Clone, Debug)]
pub struct SpeechQueue { items: VecDeque<Utterance>, cap: usize, max_chars: usize, next_id: u64, pub dropped: u64 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Push { Queued(u64), Interrupt(u64), Duplicate, Dropped }

impl SpeechQueue {
    pub fn new(cap: usize, max_chars: usize) -> Self { Self { items: VecDeque::new(), cap: cap.max(1), max_chars: max_chars.max(8), next_id: 1, dropped: 0 } }
    pub fn len(&self) -> usize { self.items.len() }
    pub fn is_empty(&self) -> bool { self.items.is_empty() }
    pub fn push(&mut self, text: &str, priority: Priority) -> Push {
        let mut t: String = text.trim().chars().take(self.max_chars).collect();
        if text.trim().chars().count() > self.max_chars { if let Some(i) = t.rfind(' ') { t.truncate(i); } t.push('…'); }
        if t.is_empty() { return Push::Dropped; }
        if self.items.iter().any(|u| u.text == t) { return Push::Duplicate; }
        let id = self.next_id; self.next_id += 1;
        let u = Utterance { id, text: t, priority };
        if priority == Priority::Urgent {
            // Urgente: descarta o que não é importante e fura a fila.
            let before = self.items.len();
            self.items.retain(|x| x.priority >= Priority::Important);
            self.dropped += (before - self.items.len()) as u64;
            self.items.push_front(u);
            self.trim();
            return Push::Interrupt(id);
        }
        if self.items.len() >= self.cap {
            // Remove o mais antigo de menor prioridade, se for menor que o novo.
            let (idx, low) = self.items.iter().enumerate().min_by_key(|(i, x)| (x.priority, *i)).map(|(i, x)| (i, x.priority)).unwrap();
            if low < priority || (low == priority && priority == Priority::Chatter) { self.items.remove(idx); self.dropped += 1; } else { self.dropped += 1; return Push::Dropped; }
        }
        let pos = self.items.iter().position(|x| x.priority < priority).unwrap_or(self.items.len());
        self.items.insert(pos, u);
        Push::Queued(id)
    }
    fn trim(&mut self) { while self.items.len() > self.cap { self.items.pop_back(); self.dropped += 1; } }
    pub fn pop(&mut self) -> Option<Utterance> { self.items.pop_front() }
    pub fn clear(&mut self) { self.dropped += self.items.len() as u64; self.items.clear(); }
}
