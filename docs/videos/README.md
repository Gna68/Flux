# docs/videos

Put the demo video here as **`demo.mp4`**. `README.md` and `README.id.md` link to it
(`docs/videos/demo.mp4`) from the cover screenshot, and GitHub plays it in the file viewer.

## Keep it small

GitHub rejects files above 100 MB and warns above 50 MB. A 30–60 second terminal recording
compresses very well:

```bash
# Shrink a screen recording: 1280px wide, 30 fps, H.264, no audio
ffmpeg -i recording.mp4 -vf "scale=1280:-2,fps=30" -c:v libx264 -crf 28 -preset slow -an -movflags +faststart demo.mp4
```

## Optional: play inside the README itself

GitHub only embeds a video inline when it is uploaded through the web editor:

1. Open `README.md` on github.com and click the pencil (edit).
2. Drag `demo.mp4` into the editor. GitHub inserts a `https://github.com/user-attachments/...` link.
3. Keep that line where you want the player, then commit.

Or make a short GIF, which works inline from a relative path (`docs/images/demo.gif`):

```bash
ffmpeg -i demo.mp4 -vf "fps=12,scale=900:-1:flags=lanczos" -loop 0 ../images/demo.gif
```

Then add `![Flux demo](docs/images/demo.gif)` to the README.
