# Art that must not be mirrored: the two bandits

**Built.** The game used to reverse the letters and the lever. The sprite
renderer (`6928c78bf`) publishes two sides with `FacingRows` and `mirror_of`.
Only the limbs, tilt and attack effects change direction. Keep the text,
reels, hat details and single lever on their physical sides.

Check all eight pairs on each sheet for equal frame counts and durations.
Compare the two signs at rest. Check both walks and attacks. The single
lever must stay on the right of the cabinet. The four arms change the lead.

**The others.** These draw letters and have only one side: `carl_stargan`, `patent_clerk`, `paul_diracula` and the practice bag (from a search of the source; not all may show words in play). Look at each one going left. Give it a twin only when the words or a one-sided thing can be seen.
