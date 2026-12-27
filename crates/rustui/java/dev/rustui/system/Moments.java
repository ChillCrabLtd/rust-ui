package dev.rustui.system;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;

/** Finds out when the clock and the calendar say something next. */
final class Moments {
    private static final int YEAR = 0, MONTH = 1, DAY = 2, WEEKDAY = 3, HOUR = 4, MINUTE = 5, SECOND = 6;
    private static final int ANY = -1;
    /** After so many years every date has been on every day of the week, the 29th of February too. */
    private static final int YEARS = 40;

    private Moments() {}

    /**
     * The first moment after another one that has these parts: year, month, day, weekday from 1 for Sunday, hour, minute and
     * second, each of which can be -1. What is smaller than all that are given is where it begins, so nine o'clock is
     * 9:00:00. Null if it never comes.
     */
    static LocalDateTime next(LocalDateTime after, int[] parts) {
        int smallest = SECOND;
        while (smallest >= 0 && parts[smallest] == ANY) {
            smallest--;
        }
        if (smallest < 0) {
            return null;
        }
        int[] wanted = parts.clone();
        for (int i = smallest + 1; i <= SECOND; i++) {
            wanted[i] = i == MONTH || i == DAY ? 1 : i == WEEKDAY ? ANY : 0;
        }
        LocalDate first = after.toLocalDate(), last = first.plusYears(YEARS);
        if (wanted[YEAR] != ANY) {
            LocalDate start = LocalDate.of(wanted[YEAR], 1, 1);
            first = start.isAfter(first) ? start : first;
            last = LocalDate.of(wanted[YEAR], 12, 31);
        }
        for (LocalDate day = first; !day.isAfter(last); day = day.plusDays(1)) {
            if (fits(day.getMonthValue(), wanted[MONTH]) && fits(day.getDayOfMonth(), wanted[DAY])
                    && fits(day.getDayOfWeek().getValue() % 7 + 1, wanted[WEEKDAY])) {
                LocalTime time = time(day.equals(after.toLocalDate()) ? after.toLocalTime() : null, wanted);
                if (time != null) {
                    return day.atTime(time);
                }
            }
        }
        return null;
    }

    private static boolean fits(int value, int wanted) {
        return wanted == ANY || value == wanted;
    }

    private static LocalTime time(LocalTime after, int[] wanted) {
        for (int hour = 0; hour < 24; hour++) {
            for (int minute = 0; minute < 60 && fits(hour, wanted[HOUR]); minute++) {
                for (int second = 0; second < 60 && fits(minute, wanted[MINUTE]); second++) {
                    LocalTime time = LocalTime.of(hour, minute, second);
                    if (fits(second, wanted[SECOND]) && (after == null || time.isAfter(after))) {
                        return time;
                    }
                }
            }
        }
        return null;
    }
}
