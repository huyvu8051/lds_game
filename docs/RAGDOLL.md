# Active ragdoll

What a zombie does when it is shot. Zombies only, client only.

There is no death clip. The body holds the pose it was shot in, lets go of
it over half a second, and physics takes the fall -- so what drops is the
walk or the run it was doing, not a performance that starts the same way
every time. The three Mixamo death clips are still in the source glbs;
`pack_for_game.js` drops them on the way into the game.

## How it works

- **A skeleton of rigid bodies.** `bone_links` builds eleven bodies and ten
  joints off `ZombieHitboxBones`. Each capsule spans its bone rather than
  straddling the head, so the mass is where the limb is and the joint's
  twist axis is the limb axis. Two bodies a limb: the hand and the foot are
  carried by the forearm's and the shin's capsule. They can still be shot --
  the hitbox table keeps them.
- **Hinges where the body has hinges.** Knees and elbows are
  `RevoluteJoint`, pointed by `flex_axis` off the torso's left and limited
  asymmetrically -- closing to `FLEX_LIMIT_*` and opening back to straight
  and no further. Hips, shoulders and the spine are `SphericalJoint` with a
  swing cone and a twist limit, centred on the pose the body died in.
- **Muscles.** `drive_muscles` writes a `ConstantTorque` per bone per frame,
  a PD servo chasing a ghost rig that is still playing whatever clip the
  zombie was in. Torque rather than a motor: Avian's `AngularMotor` serves
  revolute and prismatic joints, and every joint here but the knees and
  elbows is a ball. Both halves of each pull are written -- the child's and
  the parent's -- or the torques sum into spin out of nothing.
- **Two behaviours, one signal.** `track_muscle_targets` reads how far past
  saving the fall is from the torso's tilt (`fighting`) and which way it is
  going over. While there is balance left the arms throw out
  (`WINDMILL_RADIANS`); once there is none and it is dropping fast they turn
  over and reach for the floor (`BRACE_RADIANS`). Same axis, opposite sign.
  Only the shoulder steers -- turning every joint of a chain by the same
  angle compounds it, and fifty degrees became a hundred and fifty.
- **Stiffness that changes.** Tone rises with `fighting` through
  `BRACE_GAIN`, and a joint a behaviour is steering keeps at least
  `REFLEX_FLOOR`. A spent muscle with no reflex on it skips the servo
  entirely.
- **The hit is placed.** The struck bone takes `HIT_BONE_SHARE` against the
  torso's one, so a head shot and a hip shot do not produce the same fall.
- **A budget.** `MAX_ACTIVE_RAGDOLLS` caps live bodies at four.

## The bench

`crates/client/src/ragdoll_range.rs`, on the flat map (`MAP_ID=4`). Every
zombie is parked, one subject is stood on a mark and shot, and the joint
angles are logged while it falls.

| Variable | What it does |
| --- | --- |
| `RAGDOLL_TEST=1` | Arms the bench. Required by the rest. |
| `RAGDOLL_TEST_BONE=head\|chest\|leg` | Where the burst goes. |
| `RAGDOLL_TEST_AT=<s>` | When it fires. Default 6. |
| `RAGDOLL_POSE=<joint>` | Bends one joint to its limit and holds it. No shooting, no solver. `knee`, `elbow`, `hip`, `hip_back`, `hip_out`, `shoulder`, `shoulder_back`, `shoulder_out`, `spine`, `twist`, `default`. |
| `RAGDOLL_POSE_DEG=<n>` | Overrides the angle. |
| `RAGDOLL_PIN=<joints>` | Pins a joint shut. A pinned joint must read the angle it armed with, so this is what settles whether a reading is honest. `all` for every one. |
| `RAGDOLL_NO_TWIST=<joints>` | Holds the twist, leaves the swing. |
| `RAGDOLL_PIN_HINGES=1` | Pins every hinge to three degrees. |
| `NO_MUSCLES=1` | Gravity only, for watching the two side by side. |

Build with `--profile dev-fast`. `bevy/dynamic_linking` does not work here:
`client` exports `staticlib` for iOS, and `bevy_dylib` wants an rlib.

Two things the bench taught, both the hard way:

- **A number that confirms itself proves nothing.** `flex_axis` both builds
  the hinge and signs the log, so a knee folding the wrong way logged as
  healthy flexion for three rounds of measurement. Bend the joint, hold it,
  look.
- **Pin before reasoning.** A knee reading eighty degrees of hyperextension
  was the thermometer, not the joint.

## Tried and dropped

Do not retry these without a reason that is not in here.

- **Centring the swing cone on anatomical rest.** Worse both ways round: a
  joint already outside its cone at death is yanked into it on the first
  step, so the body arrives through a snap rather than a fall. Knees at -114
  against -48 for the pose-centred cone.
- **Deriving the hinge sign from the limb.** `axis x child_along` pointing
  forwards degenerates the moment a shin leaves vertical, which is every
  bent knee. The sign came down to noise.
- **Carrying the hinge axis into the log.** Got the same frames wrong. The
  torso reading stays.
- **A protective step.** Opening `steers` to the hip so the leading leg
  swings toward the topple. Built and reverted: nothing visible came of it,
  and the sign was a guess the arms' own convention contradicted.

## Known and left

- The head shot settles into a tangle. Not a limit violation -- the pinned
  run rules that out.
- Shoulder extension is about thirty degrees looser than a person's. It
  still reads as an arm behind a head.
- `MAX_ACTIVE_RAGDOLLS = 4` is a guess. The figure to watch on the device is
  the solver's share of the frame, not the body count.
