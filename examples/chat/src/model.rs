//! Friends, what was said, and answers that are made on the device.

use rustui::prelude::*;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: usize,
    pub is_mine: bool,
    pub text: String,
    pub at: Date,
    pub is_liked: bool,
}

/// What a friend looks like and says.
#[derive(Debug)]
struct Friend {
    name: &'static str,
    emoji: &'static str,
    color: Color,
    /// Questions and answers, which start again after the last.
    talk: &'static [(&'static str, &'static str)],
    answers: &'static [&'static str],
}

/// A conversation. Views that show one part of it run again only for that part.
#[observable]
#[derive(Debug)]
pub struct Chat {
    #[observation_ignored]
    pub id: usize,
    #[observation_ignored]
    pub name: &'static str,
    #[observation_ignored]
    pub emoji: &'static str,
    #[observation_ignored]
    pub color: Color,
    #[observation_ignored]
    answers: &'static [&'static str],
    pub messages: Vec<Message>,
    pub is_typing: bool,
    pub is_open: bool,
    pub unread: usize,
}
impl Chat {
    fn new(id: usize, friend: &'static Friend, length: usize) -> Self {
        let first_day = Date::now().adding_days(-(length as i64 / PER_DAY as i64) - 1);
        let message = |i: usize| {
            let (question, answer) = friend.talk[i / 2 % friend.talk.len()];
            let is_mine = i.is_multiple_of(2);
            let minutes = 8 * 60 + (i % PER_DAY) * 24;
            Message {
                id: i,
                is_mine,
                text: if is_mine { question } else { answer }.into(),
                at: first_day.adding_days((i / PER_DAY) as i64).at((minutes / 60) as u8, (minutes % 60) as u8),
                is_liked: i % 17 == 5,
            }
        };
        Chat(id, friend.name, friend.emoji, friend.color, friend.answers, (0..length).map(message).collect(), false, false, 0)
    }
    pub fn last(&self) -> Option<Message> {
        self.messages.with(|m| m.last().cloned())
    }
    fn add(&self, text: String, is_mine: bool) {
        self.messages.update(|all| {
            let id = all.last().map_or(0, |m| m.id + 1);
            all.push(Message { id, is_mine, text, at: Date::now(), is_liked: false });
        });
    }
    /// Sends a message. The friend reads it, thinks, and answers.
    pub fn send(&self, text: String) {
        with_animation(Animation::SNAPPY, || self.add(text, true));
        let chat = self.clone();
        Task::new(async move {
            sleep(Duration::from_millis(700)).await;
            with_animation(Animation::SNAPPY, || chat.is_typing.set(true));
            sleep(Duration::from_millis(1500)).await;
            let count = chat.messages.with(Vec::len);
            with_animation(Animation::SNAPPY, || {
                chat.is_typing.set(false);
                chat.add(chat.answers[count / 2 % chat.answers.len()].into(), false);
            });
            if !chat.is_open.get() {
                chat.unread.update(|n| *n += 1);
            }
        });
    }
    pub fn like(&self, id: usize) {
        self.messages.update(|all| all.iter_mut().filter(|m| m.id == id).for_each(|m| m.is_liked = !m.is_liked));
    }
}
const PER_DAY: usize = 24;

/// All conversations, in the language of the app.
#[observable]
#[derive(Debug)]
pub struct Chats {
    pub all: Vec<Chat>,
}
impl Chats {
    pub fn new(locale: &Locale) -> Self {
        let friends = if locale.identifier().starts_with("vi") { &VIETNAMESE } else { &ENGLISH };
        // One of them is long, to show that this makes no difference.
        Chats(friends.iter().zip([5000, 60, 9]).enumerate().map(|(i, (friend, length))| Chat::new(i, friend, length)).collect())
    }
}

static ENGLISH: [Friend; 3] = [
    Friend {
        name: "Crab",
        emoji: "🦀",
        color: Color::ORANGE,
        talk: &[
            ("Are you at the beach?", "Always. The tide is out, so there is a lot to look at."),
            ("What did you find?", "A shell, two smooth stones, and a bottle that somebody should have taken home."),
            ("Can I come along tomorrow?", "Yes! Bring boots."),
            ("How is the water?", "Cold 🥶"),
            (
                "I read that crabs walk sideways because of their knees. Is that so?",
                "It is. Our legs bend outwards, so sideways is the fast way for us. Forwards works too, but it looks silly and takes all day.",
            ),
            ("Good night", "Good night 🌙"),
        ],
        answers: &["Ha! I have to tell the others.", "Let me think about it. Sideways.", "Sounds good 👍", "See you when the tide is out."],
    },
    Friend {
        name: "Turtle",
        emoji: "🐢",
        color: Color::GREEN,
        talk: &[("Did you get my message?", "Yes, on Tuesday."), ("Are you on your way?", "Nearly there. I left last week."), ("No hurry!", "I never do.")],
        answers: &["I will answer that… soon.", "One thing at a time.", "Slow and steady."],
    },
    Friend {
        name: "Owl",
        emoji: "🦉",
        color: Color::INDIGO,
        talk: &[
            ("Are you awake?", "It is night. Of course I am."),
            ("What are you reading?", "A book about the stars. It has no pictures, only better words."),
        ],
        answers: &["Who said that?", "Look it up, and then tell me.", "Ask me again after sunset."],
    },
];
static VIETNAMESE: [Friend; 3] = [
    Friend {
        name: "Cua",
        emoji: "🦀",
        color: Color::ORANGE,
        talk: &[
            ("Bạn đang ở bãi biển à?", "Lúc nào chẳng ở. Thủy triều đang rút nên có nhiều thứ để xem lắm."),
            ("Bạn tìm được gì?", "Một vỏ ốc, hai viên đá nhẵn, và một cái chai mà đáng lẽ ai đó phải mang về."),
            ("Mai mình đi cùng được không?", "Được chứ! Nhớ mang ủng nhé."),
            ("Nước thế nào?", "Lạnh 🥶"),
            (
                "Mình đọc được là cua đi ngang vì khớp chân. Có đúng không?",
                "Đúng đấy. Chân bọn mình gập ra ngoài nên đi ngang mới nhanh. Đi thẳng cũng được, nhưng trông buồn cười và mất cả ngày.",
            ),
            ("Chúc ngủ ngon", "Ngủ ngon nhé 🌙"),
        ],
        answers: &["Ha! Mình phải kể cho cả bọn nghe.", "Để mình nghĩ đã. Nghĩ ngang.", "Hay đấy 👍", "Hẹn gặp khi thủy triều rút."],
    },
    Friend {
        name: "Rùa",
        emoji: "🐢",
        color: Color::GREEN,
        talk: &[
            ("Bạn nhận được tin của mình chưa?", "Rồi, từ hôm thứ Ba."),
            ("Bạn đang đến à?", "Sắp tới rồi. Mình đi từ tuần trước."),
            ("Cứ từ từ!", "Mình lúc nào cũng thế."),
        ],
        answers: &["Mình sẽ trả lời… sớm thôi.", "Từng việc một.", "Chậm mà chắc."],
    },
    Friend {
        name: "Cú",
        emoji: "🦉",
        color: Color::INDIGO,
        talk: &[
            ("Bạn còn thức không?", "Đang là ban đêm. Tất nhiên rồi."),
            ("Bạn đọc gì thế?", "Một cuốn sách về các vì sao. Không có hình, chỉ có chữ hay hơn hình."),
        ],
        answers: &["Ai nói thế?", "Tra thử đi, rồi kể cho mình.", "Hỏi lại sau khi mặt trời lặn nhé."],
    },
];
