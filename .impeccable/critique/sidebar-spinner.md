# Sidebar: the turning ring

Screenshot: sidebar-spinner.png (three frames a quarter second apart, then
waiting; dark above, light below; Linux, Xvfb). Drawn at 12px there; shipped
at 14px (the icon scale's step), checked again at 14.

Owner asked for a rotating circle like Orca's in place of the 3D mark on
live rows.

- Working: a faint ember track and an ember arc that turns once a second
  and breathes from 40° to 270° and back every 1.6 s; one clock for every
  ring, so they turn together and never jump when the list redraws.
- Waiting on you: the ring whole and still in the accent, its brightness
  breathing over 2 s, so it reads "stopped, for you", not "busy".
- 2px stroke as the icons; reduced motion shows the arc at rest.
- Low (watch): in light, the ember arc on white is soft; it stays above
  the track and reads as motion, not text.
