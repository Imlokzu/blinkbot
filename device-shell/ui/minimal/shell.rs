//! Joins the minimal screens into one device: launching, the home gesture,
//! quick controls, the volume wall and what screens share.
use super::home::{App, Home};
use super::motion::Spring;
use super::timer::{Phase, Timer};
use super::{
    alarm::Alarm, calculator::Calculator, calendar::Calendar, clock::Clock, converter::Converter,
    focus::Focus, messages::Messages, music::Music, quick::Quick, radio::Radio, recorder::Recorder,
    reminder::Reminder, settings::Settings, shopping::Shopping, sleep::Sleep, status::Status,
    store::Store, translate::Translate, voice::Voice, volume::Volume, weather::Weather,
    youtube::Youtube,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    App(App),
    Reminder,
    Messages,
    Voice,
    Status,
}

impl Route {
    /// The number `system.slint` uses to choose a screen.
    pub fn index(self) -> i32 {
        match self {
            Route::App(app) => app as i32,
            Route::Reminder => 17,
            Route::Messages => 18,
            Route::Voice => 19,
            Route::Status => 20,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Quick,
    Lift { y: f64, moved: f64 },
    Home,
    Screen(Route),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellFrame {
    pub app: i32,
    pub home: bool,
    pub cover: f64,
    pub lift: f64,
    pub quick: bool,
    pub wall: f64,
    pub shade: f64,
}

pub struct Shell {
    pub home: Home,
    pub quick: Quick,
    pub volume: Volume,
    pub timer: Timer,
    pub alarm: Alarm,
    pub clock: Clock,
    pub weather: Weather,
    pub music: Music,
    pub youtube: Youtube,
    pub calendar: Calendar,
    pub shopping: Shopping,
    pub calculator: Calculator,
    pub converter: Converter,
    pub translate: Translate,
    pub focus: Focus,
    pub radio: Radio,
    pub recorder: Recorder,
    pub sleep: Sleep,
    pub store: Store,
    pub settings: Settings,
    pub reminder: Reminder,
    pub messages: Messages,
    pub voice: Voice,
    pub status: Status,
    route: Option<Route>,
    /// Opened by an event, so no menu icon has to shrink back.
    direct: bool,
    showing: bool,
    cover: Spring,
    lift: Spring,
    hand: Option<Hand>,
    heard: bool,
    kept: [f64; 2],
    timer_total: u32,
    timer_done: bool,
    rang: bool,
    calm: bool,
}

/// Runs the same method on whichever screen a route names.
macro_rules! on {
    ($shell:expr, $route:expr, $method:ident($($arg:expr),*)) => {
        match $route {
            Route::App(App::Timer) => $shell.timer.$method($($arg),*),
            Route::App(App::Alarm) => $shell.alarm.$method($($arg),*),
            Route::App(App::Clock) => $shell.clock.$method($($arg),*),
            Route::App(App::Weather) => $shell.weather.$method($($arg),*),
            Route::App(App::Music) => $shell.music.$method($($arg),*),
            Route::App(App::YouTube) => $shell.youtube.$method($($arg),*),
            Route::App(App::Calendar) => $shell.calendar.$method($($arg),*),
            Route::App(App::Shopping) => $shell.shopping.$method($($arg),*),
            Route::App(App::Calculator) => $shell.calculator.$method($($arg),*),
            Route::App(App::Converter) => $shell.converter.$method($($arg),*),
            Route::App(App::Translate) => $shell.translate.$method($($arg),*),
            Route::App(App::Focus) => $shell.focus.$method($($arg),*),
            Route::App(App::Radio) => $shell.radio.$method($($arg),*),
            Route::App(App::Recorder) => $shell.recorder.$method($($arg),*),
            Route::App(App::Sleep) => $shell.sleep.$method($($arg),*),
            Route::App(App::Store) => $shell.store.$method($($arg),*),
            Route::App(App::Settings) => $shell.settings.$method($($arg),*),
            Route::Reminder => $shell.reminder.$method($($arg),*),
            Route::Messages => $shell.messages.$method($($arg),*),
            Route::Voice => $shell.voice.$method($($arg),*),
            Route::Status => $shell.status.$method($($arg),*),
        }
    };
}

/// The timer's buttons, which `timer.slint` tests itself in the standalone preview.
fn timer_down(timer: &mut Timer, x: f64, y: f64) {
    let inside = |left: f64, top: f64, width: f64| {
        (left..left + width).contains(&x) && (top..top + 96.0).contains(&y)
    };
    if timer.phase == Phase::Finished {
        if inside(422.0, 562.0, 200.0) {
            timer.cancel();
        } else if inside(642.0, 562.0, 200.0) {
            timer.another_minute();
        }
    } else if timer.seconds() > 0 && inside(502.0, 568.0, 96.0) {
        timer.toggle();
    } else if timer.seconds() > 0 && inside(682.0, 568.0, 96.0) {
        timer.cancel();
    } else {
        timer.down(x, y);
    }
}

impl Shell {
    pub fn new(calm: bool) -> Self {
        let mut shell = Self {
            home: Home::new(calm),
            quick: Quick::new(calm),
            volume: Volume::new(calm),
            timer: Timer::new(calm),
            alarm: Alarm::new(calm),
            clock: Clock::new(calm),
            weather: Weather::new(calm),
            music: Music::new(calm),
            youtube: Youtube::new(calm),
            calendar: Calendar::new(calm),
            shopping: Shopping::new(calm),
            calculator: Calculator::new(calm),
            converter: Converter::new(calm),
            translate: Translate::new(calm),
            focus: Focus::new(calm),
            radio: Radio::new(calm),
            recorder: Recorder::new(calm),
            sleep: Sleep::new(calm),
            store: Store::new(calm),
            settings: Settings::new(calm),
            reminder: Reminder::new(calm),
            messages: Messages::new(calm),
            voice: Voice::new(calm),
            status: Status::new(calm),
            route: None,
            direct: false,
            showing: false,
            cover: Spring::new(0.0, 170.0, 0.95),
            lift: Spring::new(0.0, 210.0, 0.85),
            hand: None,
            heard: false,
            kept: [f64::NAN; 2],
            timer_total: 1,
            timer_done: false,
            rang: false,
            calm,
        };
        shell.share();
        shell
    }

    pub fn route(&self) -> Option<Route> {
        self.route
    }

    /// Opens a screen for an event, without the menu.
    pub fn go(&mut self, route: Route) {
        if !self.direct && self.route.is_some() {
            self.home.close();
        }
        self.enter(route, true);
        self.cover.jump(0.0);
    }

    /// The hardware home button and the end of the home gesture.
    pub fn back(&mut self) {
        self.showing = false;
        if !self.direct {
            self.home.close();
        }
    }

    /// Local time: seconds since midnight, day of the month, weekday from Monday as 0.
    pub fn set_time(&mut self, seconds: f64, day: u32, weekday: u32) {
        self.home.set_time(seconds, day);
        self.clock.set_time(seconds);
        self.alarm.set_time(seconds, weekday);
        self.home
            .set_alarm(&self.alarm.upcoming().unwrap_or_default());
    }

    /// The physical volume buttons: one press, or held in a direction (0 releases).
    pub fn volume_press(&mut self, direction: i32) {
        self.volume.press(direction);
    }

    pub fn volume_hold(&mut self, direction: i32) {
        self.volume.hold(direction);
    }

    fn enter(&mut self, route: Route, direct: bool) {
        if let Some(Hand::Screen(old)) = self.hand.take() {
            on!(self, old, up());
        }
        match route {
            Route::App(App::Clock) => self.clock.wake(),
            Route::App(App::Timer) => self.timer.wake(),
            _ => {}
        }
        self.route = Some(route);
        self.direct = direct;
        self.showing = true;
        self.lift.jump(0.0);
    }

    /// Volume and brightness exist once: whichever screen changes them, the others follow.
    fn share(&mut self) {
        if self.volume.live() {
            self.quick.set_volume(self.volume.level());
        }
        let quick = [self.quick.volume(), self.quick.brightness()];
        let settings = [self.settings.volume(), self.settings.brightness()];
        for i in 0..2 {
            self.kept[i] = if quick[i] != self.kept[i] {
                quick[i]
            } else {
                settings[i]
            };
        }
        self.quick.set_volume(self.kept[0]);
        self.quick.set_brightness(self.kept[1]);
        self.settings.set_volume(self.kept[0]);
        self.settings.set_brightness(self.kept[1]);
        if !self.volume.live() {
            self.volume.sync(self.kept[0]);
        }
    }

    /// Music goes on after its screen is closed, shows on home and gives way to a film.
    fn sound(&mut self) {
        let route = self.route;
        if route == Some(Route::App(App::Music)) {
            self.heard = true;
        } else if self.heard {
            self.music.step();
        }
        if !self.heard {
            return;
        }
        if route == Some(Route::App(App::YouTube))
            && self.youtube.is_playing()
            && !self.music.playing().is_empty()
        {
            self.music.toggle();
        }
        self.home.set_song(self.music.playing());
    }

    /// The countdown runs whatever is open, and comes forward when it ends.
    fn countdown(&mut self) {
        if self.route != Some(Route::App(App::Timer)) {
            self.timer.step();
        }
        let seconds = self.timer.seconds();
        let counting = matches!(self.timer.phase, Phase::Running | Phase::Paused);
        if !counting {
            self.timer_total = 1;
        }
        self.timer_total = self.timer_total.max(seconds);
        self.home.set_timer(
            if counting { seconds.into() } else { 0.0 },
            self.timer_total.into(),
        );
        let done = self.timer.phase == Phase::Finished;
        if done && !self.timer_done && self.route != Some(Route::App(App::Timer)) {
            self.go(Route::App(App::Timer));
        }
        self.timer_done = done;
    }

    /// The clock, its stopwatch and the alarms never stop, and an alarm comes forward.
    fn time(&mut self) {
        if self.route != Some(Route::App(App::Clock)) {
            self.clock.step();
        }
        if self.route != Some(Route::App(App::Alarm)) {
            self.alarm.step();
        }
        let ringing = self.alarm.ringing();
        if ringing && !self.rang && self.route != Some(Route::App(App::Alarm)) {
            self.go(Route::App(App::Alarm));
        }
        if ringing != self.rang || self.route == Some(Route::App(App::Alarm)) {
            self.home
                .set_alarm(&self.alarm.upcoming().unwrap_or_default());
        }
        self.rang = ringing;
    }

    pub fn step(&mut self) {
        self.quick.step();
        self.volume.step();
        self.home.step();
        if let Some(route) = self.route {
            on!(self, route, step());
        }
        self.share();
        self.sound();
        self.countdown();
        self.time();
        self.quick.set_clock(&self.home.clock());
        if self.route.is_none()
            && let Some((app, zoom)) = self.home.opened()
            && zoom > 0.72
        {
            self.enter(Route::App(app), false);
        }
        self.cover
            .step(if self.showing { 1.0 } else { 0.0 }, self.calm);
        if !matches!(self.hand, Some(Hand::Lift { .. })) {
            self.lift.step(0.0, self.calm);
        }
        if self.route.is_some() && !self.showing && self.cover.x < 0.02 {
            self.route = None;
            self.cover.jump(0.0);
            self.lift.jump(0.0);
        }
    }

    pub fn down(&mut self, x: f64, y: f64) {
        self.up();
        self.hand = if self.quick.busy() || y < 34.0 {
            self.quick.down(x, y);
            Some(Hand::Quick)
        } else if let Some(route) = self.route {
            if y > 676.0 && (x - 640.0).abs() < 200.0 {
                Some(Hand::Lift { y, moved: 0.0 })
            } else if self.showing {
                if route == Route::App(App::Timer) {
                    timer_down(&mut self.timer, x, y);
                } else {
                    on!(self, route, down(x, y));
                }
                Some(Hand::Screen(route))
            } else {
                None
            }
        } else {
            self.home.down(x, y);
            Some(Hand::Home)
        };
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        match &mut self.hand {
            Some(Hand::Quick) => self.quick.drag(x, y),
            Some(Hand::Lift { y: from, moved }) => {
                *moved = *from - y;
                let lift = (*moved / 420.0).clamp(0.0, 1.1);
                self.lift.jump(lift);
            }
            Some(Hand::Home) => self.home.drag(x, y),
            Some(Hand::Screen(route)) => on!(self, *route, drag(x, y)),
            None => {}
        }
    }

    pub fn up(&mut self) {
        match self.hand.take() {
            Some(Hand::Quick) => self.quick.up(),
            // A tap on the pill goes home as well as a long enough pull.
            Some(Hand::Lift { moved, .. }) if !(8.0..=90.0).contains(&moved) => self.back(),
            Some(Hand::Home) => self.home.up(),
            Some(Hand::Screen(route)) => on!(self, route, up()),
            _ => {}
        }
    }

    pub fn frame(&self) -> ShellFrame {
        let cover = self.cover.x.clamp(0.0, 1.0);
        ShellFrame {
            app: self.route.map_or(-1, Route::index),
            home: self.route.is_none() || cover < 0.995 || self.lift.x > 0.002,
            cover,
            lift: self.lift.x.clamp(0.0, 1.2),
            quick: self.quick.busy(),
            wall: self.volume.shown(),
            // Low brightness really dims the picture.
            shade: ((40.0 - self.quick.light()) / 40.0).clamp(0.0, 1.0) * 0.72,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(shell: &mut Shell, seconds: f64) {
        for _ in 0..(seconds * 240.0) as u32 {
            shell.step();
        }
    }
    fn tap(shell: &mut Shell, x: f64, y: f64) {
        shell.down(x, y);
        run(shell, 0.05);
        shell.up();
    }
    fn icon(i: usize) -> (f64, f64) {
        if i < 8 {
            (
                60.0 + ((i % 4) as f64 + 0.5) * 290.0,
                137.0 + 250.0 * (i / 4) as f64,
            )
        } else {
            let i = i - 8;
            (
                60.0 + ((i % 5) as f64 + 0.5) * 232.0,
                137.0 + 250.0 * (i / 5) as f64,
            )
        }
    }

    #[test]
    fn every_icon_opens_its_screen_and_the_pill_returns() {
        let mut s = Shell::new(false);
        run(&mut s, 0.2);
        tap(&mut s, 640.0, 640.0);
        run(&mut s, 1.5);
        for i in 0..17 {
            if i == 8 {
                tap(&mut s, 790.0, 630.0);
                run(&mut s, 1.5);
            }
            let (x, y) = icon(i);
            tap(&mut s, x, y);
            run(&mut s, 1.6);
            assert_eq!(s.frame().app, i as i32, "icon {i}");
            tap(&mut s, 640.0, 700.0);
            run(&mut s, 1.6);
            assert_eq!(s.route(), None, "return from {i}");
        }
    }

    #[test]
    fn a_short_pull_stays_and_a_long_one_goes_home() {
        let mut s = Shell::new(false);
        s.go(Route::App(App::Store));
        run(&mut s, 1.0);
        s.down(640.0, 700.0);
        s.drag(640.0, 650.0);
        s.up();
        run(&mut s, 1.0);
        assert_eq!(s.route(), Some(Route::App(App::Store)));
        assert!(s.frame().lift < 0.01);
        s.down(640.0, 700.0);
        s.drag(640.0, 500.0);
        assert!(s.frame().home && s.frame().lift > 0.4);
        s.up();
        run(&mut s, 1.5);
        assert_eq!(s.route(), None);
    }

    #[test]
    fn volume_and_brightness_are_one_value_everywhere() {
        let mut s = Shell::new(false);
        run(&mut s, 0.1);
        let start = s.quick.volume();
        assert_eq!(s.settings.volume(), start);
        s.settings.set_volume(30.0);
        run(&mut s, 0.1);
        assert_eq!((s.quick.volume(), s.volume.level().round()), (30.0, 30.0));
        s.quick.set_volume(70.0);
        s.quick.set_brightness(12.0);
        run(&mut s, 0.1);
        assert_eq!((s.settings.volume(), s.settings.brightness()), (70.0, 12.0));
        s.volume_press(1);
        run(&mut s, 0.5);
        let level = s.volume.level().round();
        assert!(level > 70.0);
        assert_eq!((s.settings.volume(), s.quick.volume()), (level, level));
        run(&mut s, 1.0);
        assert!(s.frame().shade > 0.3);
    }

    #[test]
    fn music_goes_on_at_home_and_stops_for_a_film() {
        let mut s = Shell::new(false);
        run(&mut s, 0.5);
        assert!(s.home.frame().song.is_empty());
        s.go(Route::App(App::Music));
        run(&mut s, 1.0);
        s.back();
        run(&mut s, 1.5);
        assert_eq!(s.home.frame().song, s.music.playing());
        assert!(!s.music.playing().is_empty());
        s.go(Route::App(App::YouTube));
        run(&mut s, 1.0);
        assert!(!s.music.playing().is_empty());
        tap(&mut s, 300.0, 300.0);
        run(&mut s, 1.0);
        assert!(s.youtube.is_playing() && s.music.playing().is_empty());
    }

    #[test]
    fn a_countdown_shows_on_home_and_comes_forward_at_the_end() {
        let mut s = Shell::new(false);
        s.go(Route::App(App::Timer));
        run(&mut s, 1.0);
        // One minute: a short pull from the left end of the arc.
        s.down(208.0, 660.0);
        s.drag(208.6, 641.4);
        s.up();
        assert_eq!(s.timer.seconds(), 60);
        s.back();
        run(&mut s, 2.0);
        assert_eq!(s.route(), None);
        assert_eq!(s.home.frame().cue, 0);
        run(&mut s, 60.0);
        assert_eq!(s.route(), Some(Route::App(App::Timer)));
        assert_eq!(s.timer.phase, Phase::Finished);
        tap(&mut s, 520.0, 610.0);
        assert_eq!(s.timer.phase, Phase::Idle);
    }

    #[test]
    fn an_alarm_rings_over_another_screen() {
        let mut s = Shell::new(false);
        // Thursday, a minute and a half before the sample alarm at seven.
        s.set_time(6.0 * 3600.0 + 58.5 * 60.0, 18, 3);
        s.go(Route::App(App::Store));
        run(&mut s, 60.0);
        assert_eq!(s.route(), Some(Route::App(App::Store)));
        run(&mut s, 31.0);
        assert_eq!(s.route(), Some(Route::App(App::Alarm)));
        assert!(s.alarm.ringing());
        assert_eq!(s.home.clock(), "07:00");
    }

    #[test]
    fn the_clock_opened_from_home_closes_again() {
        let mut s = Shell::new(false);
        run(&mut s, 0.5);
        tap(&mut s, 205.0, 137.0);
        run(&mut s, 1.5);
        assert_eq!(s.route(), Some(Route::App(App::Clock)));
        tap(&mut s, 640.0, 700.0);
        run(&mut s, 1.5);
        assert_eq!(s.route(), None);
        tap(&mut s, 640.0, 640.0);
        run(&mut s, 1.5);
        tap(&mut s, 205.0, 137.0);
        run(&mut s, 1.5);
        assert_eq!(s.route(), Some(Route::App(App::Timer)));
    }

    #[test]
    fn screens_that_never_stop_open_fresh() {
        let mut s = Shell::new(false);
        run(&mut s, 60.0);
        s.go(Route::App(App::Clock));
        run(&mut s, 1.0);
        assert!(s.clock.frame().fade > 0.99);
        s.go(Route::App(App::Timer));
        run(&mut s, 1.6);
        assert!(s.timer.lit.x > 6.0);
    }

    #[test]
    fn quick_controls_open_over_any_screen() {
        let mut s = Shell::new(false);
        s.go(Route::Voice);
        run(&mut s, 1.0);
        s.down(300.0, 10.0);
        for i in 1..=20 {
            s.drag(300.0, 10.0 + 34.0 * f64::from(i));
            run(&mut s, 0.01);
        }
        s.up();
        run(&mut s, 1.0);
        assert!(s.frame().quick);
        assert_eq!(s.route(), Some(Route::Voice));
        tap(&mut s, 640.0, 700.0);
        run(&mut s, 1.0);
        assert!(!s.frame().quick);
        assert_eq!(s.route(), Some(Route::Voice));
    }
}
