// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Calendars and working-time arithmetic in integer minutes.
//! An instant is the number of minutes since 1970-01-01 00:00, project local time.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub const MIN_PER_DAY: i64 = 1440;
const SEARCH_LIMIT_DAYS: i64 = 366 * 20;

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

/// 1 = Monday … 7 = Sunday.
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7) + 1
}

/// Accepts `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`. Returns the instant and whether it had a time.
pub fn parse_instant(s: &str) -> Option<(i64, bool)> {
    let (date, time) = match s.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (s, None),
    };
    let p: Vec<&str> = date.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d);
    if civil_from_days(day) != (y, m, d) {
        return None;
    }
    let mins = match time {
        None => 0,
        Some(t) => {
            let (h, mi) = t.split_once(':')?;
            let (h, mi): (i64, i64) = (h.parse().ok()?, mi.get(..2)?.parse().ok()?);
            if h > 24 || mi > 59 {
                return None;
            }
            h * 60 + mi
        }
    };
    Some((day * MIN_PER_DAY + mins, time.is_some()))
}

pub fn format_instant(t: i64) -> String {
    let (y, m, d) = civil_from_days(t.div_euclid(MIN_PER_DAY));
    let r = t.rem_euclid(MIN_PER_DAY);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}", r / 60, r % 60)
}

pub type Shifts = Vec<(i64, i64)>;

#[derive(Clone, Debug)]
pub struct Calendar {
    pub id: String,
    /// Working spans per weekday, index 0 = Monday.
    pub week: [Shifts; 7],
    /// Exceptions for a specific day: its spans; empty = non-working.
    pub days: BTreeMap<i64, Shifts>,
    /// Exceptions repeating every year, by (month, day).
    pub yearly: BTreeMap<(i64, i64), Shifts>,
    /// Calendars it intersects with: a task with resources works only when all of them work.
    pub and: Vec<Calendar>,
    pub minutes_per_day: i64,
}

/// Intersection of two sorted span lists.
fn intersect(a: &[(i64, i64)], b: &[(i64, i64)]) -> Shifts {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let lo = a[i].0.max(b[j].0);
        let hi = a[i].1.min(b[j].1);
        if lo < hi {
            out.push((lo, hi));
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

impl Calendar {
    /// Monday to Friday, 08:00–12:00 and 13:00–17:00.
    pub fn standard(id: &str) -> Self {
        let shift = vec![(480, 720), (780, 1020)];
        let mut week: [Vec<(i64, i64)>; 7] = Default::default();
        for w in week.iter_mut().take(5) {
            *w = shift.clone();
        }
        Self::new(id, week, BTreeSet::new())
    }

    pub fn new(id: &str, week: [Shifts; 7], holidays: BTreeSet<i64>) -> Self {
        let minutes_per_day = week
            .iter()
            .map(|d| d.iter().map(|(a, b)| b - a).sum::<i64>())
            .max()
            .unwrap_or(0);
        let days = holidays.into_iter().map(|d| (d, vec![])).collect();
        Self { id: id.to_string(), week, days, yearly: BTreeMap::new(), and: vec![], minutes_per_day }
    }

    /// Effective calendar of a task with resources: the intersection with those of its resources.
    pub fn intersected(&self, others: Vec<Calendar>, id: String) -> Self {
        let mut c = self.clone();
        c.id = id;
        c.and.extend(others);
        c
    }

    fn own(&self, day: i64) -> &[(i64, i64)] {
        if let Some(p) = self.days.get(&day) {
            return p;
        }
        if !self.yearly.is_empty() {
            let (_, m, d) = civil_from_days(day);
            if let Some(p) = self.yearly.get(&(m, d)) {
                return p;
            }
        }
        &self.week[(weekday(day) - 1) as usize]
    }

    /// Working spans of a day, already intersected with the associated calendars.
    pub fn periods(&self, day: i64) -> Cow<'_, [(i64, i64)]> {
        let own = self.own(day);
        if self.and.is_empty() {
            return Cow::Borrowed(own);
        }
        let mut cur = own.to_vec();
        for c in &self.and {
            cur = intersect(&cur, &c.periods(day));
        }
        Cow::Owned(cur)
    }

    /// Working minutes of a day.
    pub fn day_minutes(&self, day: i64) -> i64 {
        self.periods(day).iter().map(|(a, b)| b - a).sum()
    }

    /// There is working time in the year following `t`.
    pub fn has_work_after(&self, t: i64) -> bool {
        let d = t.div_euclid(MIN_PER_DAY);
        (d..d + 366).any(|x| !self.periods(x).is_empty())
    }

    /// First working instant at or after `t`.
    pub fn next_work(&self, t: i64) -> i64 {
        let mut day = t.div_euclid(MIN_PER_DAY);
        for _ in 0..SEARCH_LIMIT_DAYS {
            let base = day * MIN_PER_DAY;
            for &(a, b) in self.periods(day).iter() {
                if t < base + b {
                    return t.max(base + a);
                }
            }
            day += 1;
        }
        t
    }

    /// Last working instant at or before `t`.
    pub fn prev_work(&self, t: i64) -> i64 {
        let mut day = (t - 1).div_euclid(MIN_PER_DAY);
        for _ in 0..SEARCH_LIMIT_DAYS {
            let base = day * MIN_PER_DAY;
            for &(a, b) in self.periods(day).iter().rev() {
                if t > base + a {
                    return t.min(base + b);
                }
            }
            day -= 1;
        }
        t
    }

    /// Adds working time. With `m == 0` returns `t` unnormalized.
    pub fn add_work(&self, t: i64, m: i64) -> i64 {
        if m < 0 {
            return self.sub_work(t, -m);
        }
        if m == 0 {
            return t;
        }
        let mut left = m;
        let mut cur = self.next_work(t);
        loop {
            let day = cur.div_euclid(MIN_PER_DAY);
            let base = day * MIN_PER_DAY;
            let Some(&(_, b)) = self.periods(day).iter().find(|(_, b)| cur < base + b) else {
                return cur;
            };
            let avail = base + b - cur;
            if left <= avail {
                return cur + left;
            }
            left -= avail;
            cur = self.next_work(base + b);
        }
    }

    /// Subtracts working time. With `m == 0` returns `t` unnormalized.
    pub fn sub_work(&self, t: i64, m: i64) -> i64 {
        if m < 0 {
            return self.add_work(t, -m);
        }
        if m == 0 {
            return t;
        }
        let mut left = m;
        let mut cur = self.prev_work(t);
        loop {
            let day = (cur - 1).div_euclid(MIN_PER_DAY);
            let base = day * MIN_PER_DAY;
            let Some(&(a, _)) = self.periods(day).iter().rev().find(|(a, _)| cur > base + a) else {
                return cur;
            };
            let avail = cur - (base + a);
            if left <= avail {
                return cur - left;
            }
            left -= avail;
            cur = self.prev_work(base + a);
        }
    }

    /// Working minutes from `a` to `b`; negative if `b` is earlier.
    pub fn work_between(&self, a: i64, b: i64) -> i64 {
        if b < a {
            return -self.work_between(b, a);
        }
        let mut total = 0;
        let mut day = a.div_euclid(MIN_PER_DAY);
        let last = b.div_euclid(MIN_PER_DAY);
        while day <= last {
            let base = day * MIN_PER_DAY;
            for &(s, e) in self.periods(day).iter() {
                let lo = a.max(base + s);
                let hi = b.min(base + e);
                if hi > lo {
                    total += hi - lo;
                }
            }
            day += 1;
        }
        total
    }
}

/// ISO 8601 duration in working time: `P5D`, `PT4H`, `P1DT2H30M`, `-P2D`.
pub fn parse_duration(s: &str, minutes_per_day: i64) -> Option<i64> {
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, s),
    };
    let rest = rest.strip_prefix('P')?;
    if rest.is_empty() {
        return None;
    }
    let (date, time) = match rest.split_once('T') {
        Some((d, t)) => {
            if t.is_empty() {
                return None;
            }
            (d, t)
        }
        None => (rest, ""),
    };
    let mut total = 0i64;
    let mut num = String::new();
    for c in date.chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else if c == 'D' && !num.is_empty() {
            total = total.checked_add(num.parse::<i64>().ok()?.checked_mul(minutes_per_day)?)?;
            num.clear();
        } else {
            return None;
        }
    }
    if !num.is_empty() {
        return None;
    }
    for c in time.chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else if !num.is_empty() && (c == 'H' || c == 'M') {
            let factor = if c == 'H' { 60 } else { 1 };
            total = total.checked_add(num.parse::<i64>().ok()?.checked_mul(factor)?)?;
            num.clear();
        } else {
            return None;
        }
    }
    if !num.is_empty() {
        return None;
    }
    Some(sign * total)
}
