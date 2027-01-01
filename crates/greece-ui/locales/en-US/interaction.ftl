# Greece interaction strings (en-US).
#
# Owned by the interaction group. Keys are named greece-<group>-<component>-<thing>.

greece-window-controls = Window controls
greece-window-minimize = Minimize
greece-window-maximize = Maximize
greece-window-restore = Restore
greece-window-close = Close
greece-interaction-draggable = Draggable item
greece-interaction-long-press = Press and hold for more
greece-interaction-swipe = Swipe area
## Formatting (agent 19)

greece-format-duration-hms = { $hours } h { $minutes } min { $seconds } s
greece-format-duration-ms = { $minutes } min { $seconds } s
greece-format-duration-s = { $seconds } s

greece-format-spoken-hms = { $hours ->
    [one] 1 hour
   *[other] { $hours } hours
}, { $minutes ->
    [one] 1 minute
   *[other] { $minutes } minutes
}, { $seconds ->
    [one] 1 second
   *[other] { $seconds } seconds
}
greece-format-spoken-ms = { $minutes ->
    [one] 1 minute
   *[other] { $minutes } minutes
}, { $seconds ->
    [one] 1 second
   *[other] { $seconds } seconds
}
greece-format-spoken-s = { $seconds ->
    [one] 1 second
   *[other] { $seconds } seconds
}
