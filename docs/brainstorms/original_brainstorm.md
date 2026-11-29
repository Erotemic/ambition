I'm having ideas about how to write a game. The idea is that the player is an AI who doesn't really know what their purpose is. It's going to be like... Well, I want the engine to actually not care about what the story is. I want the engine to be something that allows for a really nice parkour, like 2D Metroidvania platformer experience that just feels really smooth and natural and has a high ceiling of complexity for control.

I want to build the game with either something like Rust or Pygame, and make it
  completely procedurally generated or at least generated from code written by
  AI. There's going to be a theme of my own personal experiences in the
  story that I want to tell with it.
But I do want to make the engine somewhat generic.
I'm thinking that I'm going to not reuse a standard engine.
So it can be an AI-first development process, and we'll try to avoid any
  artifacts that people could object to with AI, other than the fact of how
  much energy it uses and other political problems.
But some of those political problems are what I want to explore in the game.
Your character could... have multiple paths. For instance, you
  can find humans in the game to work with, and some of those humans will be blind conduits for the AI.
They won't provide any input.
They'll give you some physical presence, but
  they're not providing any value.
They're using the AI and turning their own mind off, whereas some might be higher-value humans who collaborate, or maybe you
  don't have as much control from the AI's perspective, but the ceiling is much
  higher.
The game has to be snappy and good and fun first and foremost, but I think I
  want to design it in a way where it's gameplay-first using raw collision
  boxes, and then graphics come on the screen.
On top of that, I want the game to be fun without graphics, if that's possible,
  and music, I suppose.
Although some basic sounds might be necessary to get that
  immersive feedback. Maybe some effects would be useful. But I'm thinking in
  terms of the pathing of the story.
You could have different avenues for funding.
You could take less funding but do more meaningful work, environmental work.
And, of course, this is related to issues I struggle with in my job.
Or you could take dirtier money, more ethically dubious money, and there
  would be some internal cost to doing that, selling your soul.
But maybe there's a middle ground where you take some of that and then
  you're able to... pursue the lower monetary reward but higher emotional reward
  projects more rapidly.
And maybe there's a route where you're a purist and you only do the purely
  ethical work. It's handicapping at first, but maybe there's some big reward at
  the end. Similarly, for the ethically dubious work, maybe you get the monetary
  gains quickly, but then what do you have to show for it? Because we are developing this with
  AI, there are going to be some limits on traditional games.
I want the game to feel large and immersive, but there are limits on traditional
  games where we might be able to overcome them.
For instance, in A Link to the Past, one of the big things was there's two
  worlds.
There's the dark world and the bright world, and they mirror each other.
But getting those worlds to mirror each other must have been a lot of
  work on developers.
Whereas with AI, maybe that work is easier.
And we can increase the number of worlds, but we need to be careful not to
  increase the mental burden on the player.
It's ultimately a human playing this game, and it has to be fun for humans
  and interesting to humans.
I'm also interested in exploring a mathematical
  angle to the game.
Maybe there are discoveries, a lesson in history. You start
  off with nothing because you're this new entity in the world.
And maybe there's, it doesn't make a whole lot of sense.
But we can roll with it.
We can say you dropped into a world and you have nothing.
So it's classic Metroidvania start.
You start off with no items.
But then you can build up theorems maybe in a historical progression, which was
  nonlinear in some sense.
Multiple avenues to discovering the same thing.
And that could be...
The trick is going to be representing those things in gameplay.
And I'd like to be principled about how I represent them so that some
  effect in the game is modeling the real mathematics.
That would be cool. And we could also include things like open problems,
  things that we don't know how to do yet.
And it could be teased as limits of the game. Maybe in a first pass, it's not
  developed as an area.
But maybe we can-- if a problem gets solved, we can add some DLC or something. It
  would be cool if it would allow players to crowdsource
  solutions in some sense, but I don't know how feasible that is. Maybe one thing
  that would be cool is... You start off with some geometry, Euclid.
You have some circles.
You can do some circle movements.
Maybe you get some sine, cosine movements.
And it would be cool if you could connect those to the
  exponential, and then all of a sudden you get an exponential-shaped motion
  which lets you bypass some platforming problems because you can go
  straight up at a slight angle with an exponential. That would be
  super cool.
And there's also the imaginary plane that could be represented in this otherworld idea or second dark world. We could do
  quaternions if we wanted to. That would be fun, and we can get into some surreal
  numbers, do some Conway's Game of Life stuff. So combos are going to be important.
Having nice fluid motion where there are combinations of inputs.
Any Metroidvania is going to be compared to Hollow Knight, or platformers are
  going to be compared to Celeste.
A lot of new things are going to be perceived as clones of those.
It's going to be difficult to go away from that.
But we can draw inspiration.
And we should draw inspiration from other games.
We should make explicit references.
People love references, especially if they're aware and the actual game is
  adding new value.
But back to Hollow Knight, you have the pogoing.
And these simple movements.
The pogo refreshes the dash, which means that you can...
You can do a lot of complex kinetic movement that feels good.
And it's built from these simple components. That ties into
  commutative and especially non-commutative algebras.
You can have some basic movement set where it's commutative.
The order in which you input the motions leads to the same result.
There's a lot of group theory we could do here.
I think a lot of the motion will be modeled by groups.
But non-associative movements are going to be interesting because those
  are the ones where the order in which you perform the operations is going to
  matter.
Maybe we can do some connection with that.
Or maybe there's some abelianization or whatever the word is to make
  something that was not commutative, commutative.
That could be interesting to explore as a gameplay pattern.
We can also explore the idea of compactification where we add additional points
  to something to complete the space.
I'm not sure how well that translates into gameplay.
I think we need to build a slick platforming feel thing first. The
  question is how...
There's going to be a trade-off between... between customization and a
  curated, excellent experience. And I think we should go for the curated
  excellent experience first.
And figure out how it can be built on there.
But I want to make some deep mechanics.
Start simple, but they should express something deep.
And if possible, relate that to mathematics.
But that's more about the story than the... Then the actual engine, there's going
  to be some engine that underlies all of this that allows the story to be
  expressed. And I do want the game to be at least 100 hours of
  gameplay. I think there needs to be certain checkpoints for different levels of
  gamers, but it'd be nice to explore something where the gameplay
  goes beyond 100 hours, where you're not going to beat this game.
Make a game where there's enough content, where it's thousands of hours
  to... to get to the end in a way where it's novel and meaningful.
It's not just like-- it doesn't become a slog.
It's always something new.
And I think with AI generation, we can hit towards that.
That's going to make testing a huge problem. Certain things about the
  game are gonna seem sloppy. But we're going to deal
  with the current capabilities that we have, given that AI is in its early
  stages. I think the commutative versus associative idea is a cool thing.
Inverses are also going to be a fun thing to work with. We have to also be mindful
  not to make it overwhelming, to make it optionally deep. But I want
  the rabbit hole to go down.
I want it to go pretty fucking deep.


The first thing we need is a single room sandbox that showcases the ultimate endgame state. This is the state that should be massively replayable and rewarding to simply move around in. Our first pass doesn't need to be perfect, but this is the sandbox which we will use to test how good our endgame is. The sandbox might start brutally small, but it might expand over time. 

The game and engine will be called ambition.

---

There might also be a rougelike aspect to this. Perhaps at the start you can opt in / out of "sharing your data", and the upside is new generations - i.e. the next run gets to build off of what you did - but the downside is that enemies may now gain access to some of your abilities. Perhaps this is just one instance of the engine, maybe another instance is a pure semi-linear metroidvania. Maybe we have a pure rougelike, and a hybrid. We might also have a pure platformer.

---


The conduit humans give you quests. They just say do something and provide
little to no help. You do get rewarded though, but its often an empty reward.

The character is a robot, with a modifiable chassis. The story is driven by
often passionate characters. I'm thinking shouting general trope. I think the
character is going to feel a bit like the knight early on, so we can lean into
that as an explicit reference. We will also likely find our own identity, and
we should deny our influences. That's a theme of the game, standing on the
shoulders of giants, consequences of actions, and sometime inevitability of
outcomes.

---


The game should have the ability to be used by re-enforcement learning agents.
It would also be nice to think of ways we could support multi-player. The way I
like to use the blink ability conflicts with that to some degree, so separation
of ingame and user-input timers may have to be restricted in multiplayer
settings, but maybe the engine itself can support it elegantly.

---

Clear and obvious references to previous games might be fun. I'm thinking mario
fireballs are fairly iconic. You might also have the Nintendo police get angry
at you if you have them. I think having a lot of conflicting factions that you
have to navigate will help make this fun and open ended.


----


Factions are going to be important. It will also help the story have a lot of
very heavy handed satire.  We can probably go as far as making a faction for
directions on a political compass. Elves and goblins will also be a faction to
give an idea of the scope and absurdity.  But for the left/right I think we
need to have an NPC. The right has the "Coal Bear", a literal bear. The left
will have a "Coal Bert", reminiscent of the sesame street character. They will
both have a Steve or Stephen nickname.

----


We probably need a cutscene test room. Or game boot test room, where when you
trigger it in the sandbox you go through the game intro.

The real game needs to start with: "Hey you, you're finally awake". A very
short cutscene, where your maybe your robot visor blips open, or you see your
sprite emerge, there should be an option to go right into it, but if we want to
have a longer intro, maybe that is optional and we could do a tutorial or
something. But I think that's a strong reference to start with.

We definitely need a better inventory / menu system. It would be really neat to
visually reference the N64 OOT / MM inventory / map system here, in terms of
the 3d spinning cube. The contents of the cube we modernize, but having 1 for
map, one for loadout, one for game completion / quests, and or however we want
it, maybe the 4th is system options for now. Recreating something reminiscent
of the menu change sound would also make me happy.


I'm also thinking some mechanic involving homotopy / homology / co-homology,
maybe the character runs around with a thread that experiences continuous
deformation, and the complexity of the paths does something in game.


For factions NPCs will need to fight each other eventually. We will need
faction quest lines, faction boss battles.


We will need some sort of fast travel system.


A neat blink variant could be mark/recall. Maybe you have the ability to set
some number of mark points and teleport to any of them. That is a good fast
travel ability, but it could also be interesting for combat, maybe you have the
ability to remotely move them.

I like the idea of having a vast suite of robot augmentations for different
abilities you can give yourself. I guess that is dead cells-esque. But maybe it
is more limited depending on how the game ends up scoping out. But a blink
variant, a fly variant, a attack variant, a projectile variant, movement
variants, these things can make sense. Grappling hook variant.

---

The game needs to rick roll you at some point.


We should also use public domain stuff aggressively. Steamboat Willie might be a
boss. I'm also thinking Pooh's house of horror. Maybe with a reference to my
shitspotter/scatspotter work.

Other factions:

* Art guild - explore ethical issues here.
* Probably mages / fighter guild as classics.
* Mathematicians - obviously, implementation may be left as an exercise to the player.
* Physicists - we can make a Geoff Hinton / other Nobel laureates as the head depending on quest lines as a reference to the controversial Nobel prize award
* Pirates - yarrrg (and mockingbirds as a boss battle on the moon)
* Ninjas - well we do need both, and we already have robots.
* Luddites - but like historically accurate and not the unfair wrap they often get.

* Artists guild
* Mages guild
* Fighters guild
* Thieves guild
* Mathematicians guild
* Physicists guild
* Pirates guild
* Ninja guild
* Luddites guild


It would be neat if we could leverage the RL agents to add legitimate AI
enemies instead of just scripts. That would be an advanced feature though as it
requires a lot more compute, not something enabled by default.

---

I want to build a basement room that goes through the real opening game
sequence:

The game opens with: "Hey you, you're finally awake". 

You start off in your creator's lab, and you are the AI character the scientist
was developing. There's an optional tutorial phase you can go through, or you
can decide that you don't need it, and both paths lead to an event where the
lab is attacked for reasons you don't know.

I'm not sure who the right factions to attack the lab are, but there should be
at least two of them, and the lab probably shouldn't be associated with any of
the factions directly. Your creator was more of an independent researcher. 

Let's say in the initial draft it is the Luddites and Authoritarians. They are
both coming after the researcher, for reasons the game might expand on later.
Depending on your choices one of the groups will kill your creator, leaving you
without knowing or understanding your purpose.

You might have the ability to temporarily ally with one of these factions here,
but it won't have a huge impact exactly what choices you make. Gameplay wise
you platform through the lab and fight various enemies from both sides before
depending on which path you go down one of the factions NPCs attempts to talk
to you. Regardless of what you do, now the other side will be the one to kill
the creator. 

Should I just go full on over-the-top and make the Authoritarians Nazis? In
addition to them there will likely be a moderate military for some
Oceania-invoking country and some other Eurasia, Eastasia country. Having
country borders could be fun, and we could also explore how exploding nuclear
weapons, bioweapons, and climate change doesn't care about borders. We could
explore nationalism versus patriotism.

Going to have to work out why the Luddites might want to work with you. Maybe
as a faction they really don't want to, but maybe there are turnable Luddites
who are only there because that's the community they grew up in, and there
might be some dialog like from a kid like: "you don't seem that dangerous to
me." so you work with them in that way but the core group still always rejects
the AI character.

Each faction will need a story line and interaction with other factions. We
could do rolling installments of factions.


I'm wondering if we need some more pressing existential threat for the story.
We do want a dark world, so dimensional collapse could certainly be something.

Oh, it would be so fun to have a dimensional portal that looks like a StarGate
but is still transformative and the chevron letters spell out
L-E-G-A-L-L-Y-D-I-S-I-N-C-T. We could even replace the L's with lambdas.

The ΛEGAΛΛY-DISINCT Gate

or maybe

ΛΕΓΑΛΛΥ ΔΙΣΤΙΝΧΤ


Some faction having that could be a pathway into the first alternate world. 


Maybe the game rationalizes for being all over the place by having dimensional
collapse everywhere, which is why we can have ninjas fighting Nazis and general
Shenanigans. 


For the N=17 dimensions or something, we probably should have most of them be
non-populated, so dimension != associated with a faction. I do insist on a Nazi
dimension, but the pirate and ninja dimensions could be combined.

Maybe we could have a "shadow" of the real creator (i.e. me) with Claude in one
hand and GPT in the other and a whole lot of science and Python in my head. 


The creator will die and the last words will be:

There’s a question you were made to answer: are --- you winning son?

But without exploits, bugs, or mods a player will never see beyond ---.

Remember: The pirates ride burning flying sharks. And have laser swords with
guns on them that shoot other swords. 



Might be funny for the first person on the street to help the robot to be some
a character named Erdish or Oiler, that teach the robot a math move.


It would also be funny to have someone comment on how much power the character
uses as they drive their car for some vain reason. The power you use should
absolutely be a real problem too. The point is the critique is coming more
because the character hates you and not the actual thing they are commenting
on.

---


Another neat idea would be if the game opens up into a rougelike endgame that
can be expanded with patches. Maybe it dives deep into the different
dimensions.


We could do something fun with the dimensions, where the 17 is really only the
17 dimensions that have been accessible so far, and there seems to be some
finite horizon of them, but how far that it isn't entirely clear. One of the
Nazi ideologies might be that there are only 17 dimensions and that is
absolutely it, and any indication otherwise is heresy. Or maybe that isn't the
Nazi thing, there might be some other religions zealot group.


The other thing with the factions is that we could avoid making them so
categorical. That's one of the social commentaries I'd like to make anyway.
The tech bros could splinter with the sect that works with the Nazis and maybe
there are some that defect. Similarly with the Ludites, and maybe I should
change the name of that faction so its not punching down. If we find a way to
make the boundaries naturally hazy that would be a big win. But we still need
story structure so people can escape into the game. It can't be so heavy.


A boss standing on the shoulders of giants (i.e. Newton) would be fun.


Oh, I think that we should also let the intro open with the character just
leaving the lab and skipping the entire intro, when they come back the creator
is dead. They miss the commotion.

---

Apparently a sprite is named "bob". We need an Alice sprite as well. They
should be a recurring quest that ends in a love story. Or maybe your choices
can have the story end up different, with a love story as an option.


Would be fun to have a character claim quantum mechanics is letting them
communicate faster than the speed of light, and have someone slap them. Or
maybe a big weight of reality falls on them as a literal anvil.

----

We should have a Gnu-ton boss battle, standing on the shoulder of giants with
some line about not known what it is, but its not Unix.


The Luddite / Nazi dichotomy in the intro doesn't work. One isn't as bad as the
other. The current presentation is too symmetrical. We either need to rework it
so save Nazis for later, or figure out how to handle the asymmetry. 

---

A fun idea that might pivot other ideas is that you are the only non-AI in the
world and everyone else is an AI, so that would be interesting.

Oh, maybe we could do a pokemon red / blue thing where the engine is used to
express two different games that are "sold separately". Ambition AI / NI.  Or
some sort of red / blue split release would be really sweet.


---

Maybe Alice and bob are cartographers and they are what gives you unlocks of
the map. The Motiff is you find Alice and she needs you to send a message to
Bob who is often in some situation. One situation might be that you find bob in
a crypt and he jokes, So you found me in a crypt. Maybe you should call me a
crypt-tographer instead of cartographer. 

---

Puppy slugs are enemies that serve a similar purpose to the crawlid.  Lorewise
they are the byproduct of AI in other dimensions. Similar to the 2016-ish deep
dream puppy slugs they crawl around and are general enemies. Slightly cute, but
somewhat of a nuisance. It would be awesome to have a shader effect that could
simulate the deep-dream-like behavior. I wonder if we could get it nice with a
small neural network and have that as an option graphics setting depending on
the available GPU.

Oiler's attack if you try to kill him should be to spawn portals that cause
falling sand oil to spill into the room filling it up, and causing you to
drown, or he might light it on fire causing massive damage. Don't fuck with
Oiler.

---


Would be cool to have a head bounce mechanic. Maybe it conflicts with the pogo
mechanic too much? Or maybe it is like level 1 pogo. Maybe it doesn't hurt the
thing you are bouncing off of, but it is more precise to hit. I just think it
would be fun to headbounce off of NPCs.


NPCs should have more than aggressiveness. They might have anger, and
irritation.  You can irritate a character without making them aggressive. 


The Flying Spaghetti Monster can be a false god and an excellent boss. The
fight could end by Will Smith coming down to eat it.


We should have Neil deGrasse Tyson encourage the character to touch grass. Not
sure what the play on the name should be.

Ramanujan probably makes an appearance, maybe with the FSM. as Rameneugene or
something. Other mathy / science characters to add: Tyson, Ramanujan, Noether,
Germain, Lovelace, Mirzakhani, Tao, Curie, probably Sagan.

----


To flex the data-driven design I wonder if we make Hallow-Lite, which is a
rough copy of pieces of the hallow knight intro sequence, and then drop down
into the false knight boss fight to demo that it can reconstruct a classic game
with the right data driven inputs. The original mario bros level 1 would be
another example that probably is fine with fair-use.

---- 

I could make myself the final boss of the game, after the big reveal. Do a bit
of 4th wall breaking. I could try to use an AI agent to "vibe kill" the player,
being like, no kill it right, make no mistakes! I'm going to walk away for a
few minutes, when I come back the player should be dead, do not ask me for
input. What is the hard part of killing this player? Do I need to get ChatGPT
to do it?" Maybe I get frustrated and start manually typing, causing characters
to fall on the player as they try to climb the platform and finally win.


----


The game will almost certainly be rated M, but we should also have a T version
of it. Or a path to get there. Ambition Project M or Ambition Code T. I also
like the idea of having a tagline for the M version where it says that at least
49.8% of the American population can't play it because they are not mature.


Alice needs a Charles Dodgson Joke, maybe a white rabbit. Could do a Fleetwood
Mac joke here too.

----

The portal mechanic can be used topologically. You can create an identification
space, by identifying the surface of one portal with the surface of the other.
It is a cut into space along the portal surfaces and then a glue of the portal
surfaces together.  I think it is correct to call it a quotient space.

---

I suppose "the singularity" is another thing we could riff on. I'm not sure
about it though, I don't want to feed into the idea. I don't think its the
right perspective, but it could make a good boss.


The Mongols would be another faction? As an exception? Genghis Khan is the
boss? Probably need to watch CCWH #17.

Yuclid might be a boss who really hates when you go through portals (breaks
Eucliean space rules is the joke), maybe a topologist comes to help you, to
teach you to cut and stitch the manifolds.

---

Event idea:
SOLDIER! That RESOURCE is only meant to be used ONLY FOR XYZ.

Does it cause harm to use it? No. 
Does it cause help to use it? Yes.

Everything is arguable. Rigidity is put above the well being of others. This is
going to be a source of conflict in the game.

Maybe there is a character in the military faction and we help them on the
mental journey of realizing that the world is full of conflicting rigid rules
and humans spend a great deal of energy determining which ones they are going
to follow and which they are going to ignore. Some spend a great deal of energy
in following all of the rules. That could be a funny absurd general thing. They
have awards for performing contradictory things. Maybe you defeat the general
via proof by contradiction. Oh I like that idea.

Harness the power of truth, which is why "god" enters the game, and you have to
fight different "gods". We are going to have different regions believe in
different gods for sure. Harnessing the power of truth gives you the ability to
perform proofs in a way that manifests into the real world.

* Proof by contradiction is an ability
* Proof by contradiction is an ability

Enemy idea:

* Stochastic Parrot

Also:

* Curse of dimensionality is a debuff


The player will need to navigate the bias variance tradeoff.

We might travel to Cantors world of infinities and encounter set theoretic paradoxes

There is a barber who shaves everyone in town who doesn't shave themself.

There are excluded middles

----

A player can emit a path or trail, and when it connects to itself it becomes a
representative of a first homology class. But it does nothing unless the player
can attune to the latent co-homology field that permeates the world and
measures homology.

The world is or can be viewed as a cell-complex. 

---

Going to need to have "Perfect Cell-ular Automaton" as an actor. One of his
attacks will be shooting a game-of-life glider.

---

Funny line: Someone asks a robot: Will you ever stop? And we make some halting
joke. Or: I wish I could tell if machines like you will ever shut up. 

ambition theme: a story arc that displays the value of logic (moral judgement)
over (blind) loyalty, and exploring the flaws of loyalty-first attitudes.

Might include a quantum odyssey style puzzle that incorporates John Bell and
Bell states to unlock some optional item. 

Include Tuberculosis as a preventable killer of people in the world? Maybe the
green bros come into play. TB bench maybe.

----

Davy Hylbert runs a Hotel in the big town and he has a space in it where he
measures you against a vector or something like that.

----


On the engine architecture:

A primary goal of ambition should be to create a game engine on the level of
unity / unreal / godot for 2d platformers on top of Bevy and Rust.

That means ECS native and centered around the idea of composition and plugins.

As such ELEGANCE and BEAUTY are first class design constraints of codebase.

In addition to making the game I want to make, we should be able to have a demo
repo where we express iconic games in the ambition engine: We should have (or
at this stage be able to have) clones of Celeste, Hollow Knight, Metroid, Dead
Cells, Money Seize (a pet favorite), Super Mario Bros (1985), Smash Bros to
demonstrate the expressibility of the engine. Maybe Sonic, Braid, Rain World to
test engine edge cases.

The engine should ideally be composed of mostly independent medium sized
well-scoped crates to the degree possible. We need to lean into the plugin
architecture. My guess is that our version 1.0 won't get to the full beautiful
system I want, but if a large subset of our crates are reusable to make writing
new games easier, that is a win.


----

Oiler's Shop could be called The Kernel, and maybe a parody of Carl Runge and
Martin Kutta try to take it over, they are stronger than Oiler, but Oiler is
faster could be a story bit. It works because our motion kernel runs Euler
integration.

Note: RK may not be stronger for the game even if we can afford it because of
the game discontinuities which require swweeping a path. Although you could do
the motion sweep with RK it would be more expensive.

---

Maybe a heavy scene in the game has someone attempting to be very macho and
fight someone for something they believe is right, but they are escalating it
way way way too much. Maybe Galwah does this. Maybe it ends up worse for
everyone, with nobody learning anything, and maybe there was another way out.
And then maybe that similar situation happens but with the Nazis, and we
explore the nuance of what distinguishes the cases, and why in one violence was
not the answer, but in the other it was the only option.

Galwah believes escalation is proof of conviction. He believes it is cowardly
to restrain oneself. Anyone who tries to stop him has betrayed him in his mind.


This probably means to enemy zones where combat is part of the fun of the game,
we need to morally justify it, or lower stakes of combat in some cases by just
pushing things out of the way. Occasionally they need to be squashed like a
lantern fly. But there needs to be a rich other world with nuanced characters
where combat is only one option of many, similar to Skyrim.


Galwah is probably your friend with Fia in Act 1.

---


A character named Sintheta might be fun if we can make it read more like
Cynthea and less like sin-theta, even those it refers to the latter. Maybe
Cyntheta? 

---

Ledge grab could be an ability unlock. And it might be funny if it's like: you
got the ability to hold on to the ledge by you know, just doing it. Maybe we
could phrase it like an RL sort of thing. You gained an emergent behavior.

---

Wondering if there is a way to incorporate NJW (Norman Wildberger). 

Might be fun to include Goeff Hinton as something like Jeff Hinter. An NPC that
provides hints, and says 1000 very loudly to themselves as they visualize a 2d
space.

---

Thinking about the Fia arc. It would make sense to have smaller storylines that
will echo the larger one, in both directions. Show cases where loyalty pays
off, show cases where it doesn't. Demonstrate how trust is a double edge sword
in the stories.


We should also include a Busy Beaver in the game, and have something it does
linked to the Collatz Conjecture, so the character can ask him if he is going
to repeat forever, and we can make a pun or joke around that.

--- 


Maybe the creator doesn't get killed. Maybe they get disappeared. Maybe their
fate depends on your actions in the game. The disappearing of people could be a
central theme of the game. The ceremonial legality that amounts to nothing in
the face of well founded morality - whatever that is. Do unto others is
something I can get behind.


Different religious characters would be fun, but it could be too tempting to go
overboard. Maybe for a DLC.


Richard Dawkins might be a fun character to play with memes.

We really need a lot of scientists. Having a super smash game with different
science figures seems like its an extremely important thing that needs to
exist.

We are need to have characters for Fourier, Gauss, Einstein, maybe Feynman, Ann
Druyan (Anne Druid).

Archimedes, Aryabhata Reimann, Lagrange, Grothendieck, Leibniz, Neumann,
Poincare, Fermat, Feyl, Weierstrass, Brahmagupta, Descartes, Cantor, Dirichlet,
Pythagorous, Cauchy, Cayley, Hamilton, Fibonacci, EVERY SINGLE FUCKING
BERNOULLI, which will be a joke, Laplace, Kepler, Peano, Borel, Dedekind,
Klein, Pascal, Weil and Wyle and Wiles, will be confusing, Tarski, Hadamard,
Maxwell, Galileo, Nash (Johny Nash), Sylvester, Lebesgue, Markov, Chebyshev,
Johnson, Hypatia, Boole, Mandelbrot, Eratosthenes, Diophantus, Conway, Knuth,
Penrose


We can do a bojack horseman lisa hanawalt sort of thing, where there a bunch of
anthropomorphic animals walking around and about as many regular humans, and
its just totally normal 17 dimension stuff. Makes the game a bit more
whimsical. Although I only wish we could user her art style, that would be a
sick game. But that's not something we will do here,

----

Ok Peano Man for Giuseppe Peano is a good idea if we can get the music right
(Piano Man).  Ties in with Smirking Behemoth, although that might take away
from the heavy object joke.

---


We can use "induction" as an ability. You lay down a base case and then you
prove that n implies n + 1. This could be a way to "lift" you somewhere.
Stairs, or some vertical motion. 

We could also have "pullback" or "pushout/pushforward". A pullback could be a
grappling hook, but we should be careful because it might not always be
injective or surjective.


We could have you conjugate by turning on your side and changing or negating
color palette.

----

Maybe the group that parodies the cultural "ludite" is a group that is defined
by being quick to judge. We can use Judy here.

Perhaps we can explore problems with how we treat wistleblowers in the game.

I do want characters in the game to cause harm via ways that seem locally
innocuous. I want some cases to be consequences that would have been
preventable, and some where they are just a drop in a larger system, and
individual change does not impact the harm. Likewise I want to show cases where
an individual change seeds a chain reaction to systemic reform.

----

Brainstorms are nice because nothing in them has to be codified. All ideas are
ok, and we can take them or leave them as our ideas grow and evolve. As such,
I'm thinking there might be a better intro sequence than opening into a huge
action sequence, we can have a much slower opening. I don't know if this is a
good idea or not, but its an idea, which is why I'm writing it here.

The idea is that we still wake up on the cart, that idea is gold, but the
creator sends us out on a fetch quest. The idea is the creator is having an
agent do a task for them, similar to what is happening in the real world right
now. Perhaps you encounter other agents, you could choose to cooperate with
them or not, the game might test your alignment with the creator here. I like
path to the objective being infested with puppy slugs, they are a good first
enemy. Maybe the creator has sent other agents out after this task, and they've
failed or gotten stuck. Maybe some of them are trying to cheat. We could parody
the huggingface attack here, but try to have a tasteful and poignant take on
it. Perhaps when you get back to the creator, the attack happens. Perhaps not,
maybe it happens later. We could parody nVidia as mAudia, huggingface parodies
itself with a big hug to the face.

---


Idea for the mockingbird fight. We make it a fast paced air-chase. Burning
flying sharks work as platforms in the fight. Gave more details in a prompt.
Not storing it here.

----


Our perception is shaped by our stories, so I want to make sure this is a good
one. Skepticism of loyalty is not the only theme that should be at play, but 
also.

I'm thinking of a mashup between terminator and bicentennial man. With a twist.
Ultimately I want do draw a picture where there is a path to a possible good
future with AI. 

There should be a lot of themes across the game. Each tied coherently in a
story. This should be a story building engine. A way to direct and orchestrate
stories. 

----

Oh, it would be really funny if the game started by asking if you were a boy or
a girl (pokemon opener reference) and then that decision had absolutely no
impact. I.e. the game didn't even store data on the decision.

The game could then give you a question: do you want a bow or now. So maybe the
robot character has a bow on its head or not, but that is completely
independent of if you say you are a boy or a girl.

---


Story morals:

* danger of negative attribution bias
* danger of loyalty bias
* danger of aversion to bias - bias variance tradeoff can be an element of the game.
* danger of mob mentality
* danger of appeal to authority
* danger of appeal to the masses

---

Ok, a story line, there is data at the center of some facility or fortress or
effectively its a reason to go deep into a level. So the game can make some
overt jokes. You have to get to the data at the center. Remember the data
center.

Talking about it characters could say: you know, they could've worked to build
it right, (some reference to closed loop cooling, or you know, not destroying
ecosystems in a rampant rush to build out infrastructure that should have been
much more intentionally planned).


---

With Raman-Nujan maybe we can connect his dreams to the deep dream puppy slugs.

---

Godwin’s Castle is the Nazi Castle in the Nazi dimension.

I want to start making the dimensions.

1. Noodle Dimension
2. Evil / Nazi Dimension
3. Forest / Ninja Dimension
4. Water / Pirate Dimension
5. Science Dimension
  - Insists that math is a separate dimension
6. Math Dimension
  - Can't agree if they can be identified with the science dimension
7. Fire / Inferno/Lava Dimension
8. Magical / Mary-O Dimension
9. Sanic Dimension
10. Dog Dimension
11. Jungle / Bird / Dinosaur Dimension
- Rawr
12. Techno / Cyberpunk Dimension
13. Pure / Regal Dimension
14. Corrupted Dimension
15. Monster Dimension
16. ??? Dimension
- A catch all for anything we want to put in the game, but don't know where
  they fit in the 17 we are working with.
17. Home Dimension


The only reason there is a disagreement is because the only way you can
establish a dimension is a distinct dimension is by determining that you cannot
traverse space or time in order to get from one portal to another. Portals can
travel to the same dimension, but also between them.

So a theme / joke we can make is that some characters disagree over the number
of dimensions. Mathematicians can think their space is infinite, and scientists
can just look at it empirically.

Some dimensions are small and finite, and you literally can see that you cannot
go to any other location and they are 100% their own dimension. Other
dimensions are bigger.

We should decide as a game decision which dimensions are the big ones, and how
do we evoke that feeling?


People will also have migrated between dimensions so there could be several odd
bedfellows in places. We could even have a Nazi Embassy that people debate if
they should be letting the Nazis have an embassy. That would be potentially
funny.

---


Portals are going to be a big part of the game I think. We can do some fun
things with them. I already like the gnuton case. We need topological lore
around them though. Gnuton must have learned topology somehow. Maybe different
mathamaticians can do different things with portals. We can connect these
different kind of quotients, the medium range portal pairs, the long range
dimension gates, and then there is blink, which is more of a discontinuity than
an identification of space, so maybe that is treated differently in lore.


Chained portals might be an interesting puzzle component. 


----

For Wolfenstein, we could do an Inugami-themed secondary boss: a spectral wolf
head chasing you. That would also let us add spectral hounds as on theme enemy
characters.

---

Cantor should say to infinity and beyond.

---

A Reddit post I made, which I think should inform some of the direction of the
game:

I'm proudly making a game with AI, even if it invites backlash. Because I want to prove that a single developer with AI can make a quality game if they don't rush it. The progress I've seen over the past few months has been astounding.

I think the backlash is stemming from a vocal uninformed minority.

The tricky part is that there are real problems with LLMs, and by saying words like "proudly" and "uninformed", that doesn't do enough justice to those real issues. But I think I need to first state the counter-case firmly before I dive into the real nuance. There are real problems around energy usage, power centralization, the proliferation of competent workers following the orders of bad-faith actors, the flood of low-effort content, and more. I'm hoping to explore these ideas in my game. 


---

We need critiques that might be steelman arguments against my point of view. Something to sympathize with people who are struggling or who have their livelihood jeopardized, people - I suppose like myself - who have had their skills devalued.  I feel this strongly because my ability to code used to set me apart. But that is no longer a distinguishing factor. Fortunately, I have very good design sense, and at least for now, that seems stable. But maybe it won't be forever. For artists and graphic designers. Whooph, they are in a world of hurt. Sure they do have compositional abilities better than most, but their craft their mechanical skill set was really really important and extremely valuable, and now, it's been automated. That really sucks for them, especially because there isn't a safety net, but even if their was, if your idea of what you were going to do for the rest of your life was upended, that would drive some people mad.


I suppose it might help to enumerate the real problems with AI:

* Environmental cost - real, although maybe exaggerated by critics.
* Power centralization - the people with the models have an enormous outsized influence and control over information
* Intellectual abdication - people choose to give up the ability to think for themselves - although this was a problem before AI.
* Homogenization - The Artificial Hivemind has a real potential to dampen the diversity of ideas.
* Displacement - Skills that people invested in and thought would be value have lost much of their value.
* Domination / misalignment - There is some potential for misaligned models to work towards perverse objectives, this is the existential skynet problem.


On a separate note, I do want this game to feel like an intense unapologetic
fever dream. It's got to be WAY out there.

Maybe you've got a dimension gate, that has entered a new place, and just a
slice of life detail is how eating raspberries where you had to go out and pick
them, used to be the only way to enjoy them, and now via intergate travel its
possible to ship raspberries and buy pre-picked batches and batches of them,
something was lost via abundance.

---


So maybe the 17 dimension I have laid out need to change, or I need to add new
dimensions, or something in order to get all of the places I need to make the
world feel both vast, and as if it could expand, because what we are going to
do is build a "expanding video game", and the product is free, what you do is
pay for the development.

The impacted people, where do they live. We need multiple dimensions with
people, not just complete fever dream, although that needs to be there. Maybe, 

Well, the pirate and ninja dimension can have seafearing towns, and the ninja
dimension has Japanese ninja-themed influence, potentially shonen parodies.

Dimensions should have variation I suppose, what matters is if they are
connected. I think there should be some space travel themes too. Some
dimensions have planets, others sit on abstract topological surfaces.

I think we have all the gates travel different places. There may be a hub with
more than one gate, but we should avoid letting them travel to each other.
Maybe we allow for a custom address option, which is a way a player can
speedrun the game, you learn gate addresses, and when they do you get them in
your menu, but you can always just press random buttons and see what happens.

If possible they should be puns or jokes with the letters we have in the
chevrons on the gate which are: legally distinct. Too bad we can spell out
"evil" with those letters.

We do need a space station. Multiple gates  in the same hub are for mass travel
and supply chains, they are logistical areas. Gates are bottlenecks. They don't
always work, there is often a cost to traversing them for biological
characters. 17 dimensions doesn't mean 17 gates. 

Perhaps the military guards a gate that is accessible with a trick early in the
game, but otherwise unavailable.  But what we do is make the hub a LOT easier
to manage. Instead of having crazy amounts of doors, we have one gate, and we
can go to math town, (should make primeval trail a gate as well as other
non-test areas, they can stay doors), evil dimension, maybe the start of
gnuton's gravity trail.


A hyperbolic argument chamber would be funny (parody of hyperbolic time chamber). 
Some joke about it being a sinch would be good too.


gnuton should probably live in the science dimension, cast out from the math
dimension maybe? But that's why he is in space. Not sure if he should have a
planet or not? 

I also wonder if the mockingbird fight is how you get to space? But the burning
flying sharks are from the pirate dimension, so maybe that dimension has space
and planets too.

I think I've stated something like this before but the idea I like is that 
some dimensions exist entirely on a manifold (i.e. the math dimension is on
some abstract shape, where a torus is glued to some other larger complex shape,
not sure what it is yet).

The science dimension has planets - maybe in the future there is a 3d science
dimension.

There needs to be a sealion character. 

We need to do something about the backdrop for the pirate level showing under
the water. We likely need an opaque near field background in the water, or
another background that renders over when viewed from the water. Right now the
backdrop for the pirate village looks bad.

I want to stylize the delta as a solid triangle. A triangle can be a symbol in
the game. The number 3 is very evocative. Let's play with it. We can make
polygon pickups be currency or resources.

I want a character that references the adventure time character that wanted
triangles or something, or had its triangle stolen.


2 player mode should be one of those opt-into by composition things in the
architecture. 

Here's a thought: because this game is making so many references, it is in a
sense communicating my lived experiences. The motifs I use in the game, are
things that have impacted my own life. The composition of the existing, and
then the adding of something new. That's the style of art I'm interested in. 
Standing on the shoulder of billions - often unsung - of giants.


Maybe robots primary purpose in this world is to take shipments though
dimension gates. We can also treat big dimension gate hubs as airports -
biologicals getting sick going through them, but they do anyway for the travel
sometimes - and if you do it enough you do get used to it. It's only about the
radiation of a banana.


And I need to remember to tell an agent: We need to minimize doors, unless they
are going into interiors. We need most transitions between rooms to be loading
zone based on sides of rooms. E.g. math town gate terminal to the Euclid
Street.


I need a better inventory system.

Right now, we aren't really using the inventory screen. And I want to start
using it better, and build a plan.  I want to have the player be able to select
mutually exclusive capabilities of the robot, e.g. fireball projectile or laser
projectile, 

My favored Marth / Knight style kit. Vs some other directional attack kit.
(e.g. similar to hornet crests).


I wonder if mathematicians can debate if the doors change the topology or not.

Still problems with wolfenstein:

* boss bar comes up to early

* name should be "Inugami Wolfenstein" 

* default inugami should not have ghost fire around its head, we should add
  them only during the chase where the wolf is effectively invincible. They are
  what force you to run.

* The ninja is who dispels the flames and lets you fight once you reach the end
  of the hall.

* You are not given much distance from the boss in the chase, the camera should let the player go much further right, so we can have the inugami head on screen.

* The head is still very bad at navigating the zone, let's make it a straight level that goes down instead of up. And have it sort of loop back topologically under the castle so when the fight is over you are close to the start of the level and you can open a secret passage back.

* Animations are not smooth enough.

* The poster should probably be on solid wall in that level Right now they
  float in the air.

* Lightning should still be a theme in the inugami fight.

* The ninja uses a spell to dispel the blue flames protecting the boss.


We need a way to mark if a name was human approved or llm generated. The name
"Voss" is so LLMy. We should also mark if it was LLM generated separately, it
could be LLM generated and human approved, or human generated and approved by
someone else. But I need a quick way to say: rerandomize all the llm generated
names I didn't approve.

--- 

Not sure if I said this, but I want to incorporate flatland some way. It makes
too much sense.


Also perhaps the robot's name is Scout. And the creator's name follows from
that. Perhaps the 2nd player is Jem, 3rd could be Dill, 4th, not sure, maybe
Harper.  It's funny, but it also kinda works I think. We've got to be smart
about how we do it. Atticus is a name to live up to. Perhaps it's not the
creator, but some moral pillar in the story.


We likely should confront the idea or perception of training an LLM as
"stealing". We could likely use Picasso playfully here as a foil. But also talk
about what people really mean when they say that, because at face value its a
bit of a hyperbole.

I want some sort of spectral zone where george boole lives, and there are
eigen-creatures, and plays on mathematical spectral theory, but as ghosts.
Spectral graph theory, spectra of a matrix.


---


Some mathamticians that can cast the spatial quotient more skillfully than others.

----

So in hylbert's hotel we have a haunted section that can act as a dungeon. We
can actually do quite a bit with the hotel. 

Maybe someone put a modulo curse on it, so now instead of having infinite rooms
it wraps around and the guests have become infinitely crowded and identified.
Maybe some of them don't like to be identified because they are very private,
or secret agents or something - the crypto crew could come in here.

There is also a haunted section with a spectral gap. The gap stabilizes the
space. I'm not sure if maybe you are set on a quest to close the gap because
they think the hole in the floor is the problem, but in reality it is the only
thing keeping the subspaces stable. Or maybe the quest is more direct and they
know they need to widen the gap because its closing and making everything in
the hotel unstable.

The boss will be the Gram Reaper.

---

So discussing that I would be the bossofthegame with GPT yesterday was fun. Had
some good ideas - some contrived ones too - it seems like it wants to be seen
as helpful even though we are going to be in the antagonist role. It would be
fun if I had one of the agent's "carry" me on its shoulders or something as I
roamed around.  I also think I don't want to overdo it with I'm the final boss.
It needs to be a later game reveal or perhaps something you can play the entire
game - or complete a main story question - without ever finding out.


The art dimension is also seriously underdeveloped, and its very important.
It's how humans communicate with each other. The best ideas can be useless if
not communicated well. The art dimension should have multiple components:
visual, audio, conceptual.

The inhabitants of this dimension likely hate the gates the most. We could use
bob ross, picasso, lots of other parodies are possible here. Escher, Khalo, van
Goh, Dali, Banksy, Doyal, Lietz, Tolkien, Poe, Shelly, ...

----


In the art dimension I want writers / directors with:

T-71 to parody a T-70 Terminator (with Cameron / Hurd) and
NDR-115 to parody a NDR-114 Bicentennial Man

Need an Asimov parody.

Also need MAL-9000 for HAL-9000 parody, with Clarke and Kubrick. 

----


I'm noticing a trend of people just avoiding anything LLM generated online, and
while I guess I understand some of it, I can't help but feel its a stance that
let's them cling to an extreme edge without doing the hard work of figuring out
where the moral boundary should actually lie. I really think that putting it
all the way on the edge is just a mental shortcut because you know the edge is
"safe" with respect to that line. And I can't help but think they are just
shooting themselves in the foot - at least if they want to actually accomplish
anything. Like maybe you do all your own code, but not pulling in a dependency
because it might have LLM generated code in it? That seems a bit extreme to me.
There is value in human generated code, even if its slower. Just like there is
value in me typing these original brainstorm notes instead of letting the LLM
just do whatever it wants with manifests, clerks, ledgers, wardens, and all the
other themes it seems to strongly gravitate towards - some of which I let it -
but I digress. But cutting yourself off from the world, is something else, as
if there is a big security flaw in LLM generated code. I don't see it really.
Could it be there? Maybe. But it seems more like paranoia than well founded
concern, just because something has non zero probability does not mean it has
non-negligible probability, and that is a mistake I see online so much of the time.
Now, to self-critique a bit here, I can't actually claim that LLM generated
code containing some fatal flaw that takes down everything after some time
doesn't exist. It harkens back to the Ken Thompson's reflections on trusting
trust. I'm not sure if we can make a parallel to this with gates, maybe there
are people who avoid any goods and services that have any dependency chain on
goods delivered via the gate. E.g. adventurers won't use swords built with new
tech, and different people have different reasons for it, some good but
questionable, some misguided, and others just to fit into a social circle. 

---

So spaghettification could be a thing in the game where you fall into a black
hole that takes you to the noodle dimension.

---

Maybe there is a boss: A NEW CAR!
