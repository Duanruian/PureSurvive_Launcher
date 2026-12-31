let seed = 846;
const r = () => (seed = (seed * 16807) % 2147483647) / 2147483647,
  pick = (a) => a[Math.floor(r() * a.length)];
document.querySelectorAll(".product canvas").forEach((el, i) => {
  let ctx = el.getContext("2d");
  for (let j = 0; j < 3; j++) {
    ctx.setTransform(
      j === 1 ? -1 : 1,
      0.5,
      j === 2 ? -1 : 0,
      j === 2 ? 0.5 : 1,
      j === 1 ? 36 : j === 2 ? 18 : 0,
      j === 2 ? 1 : 10,
    );
    for (let x = 0; x < 18; x += 3)
      for (let y = 0; y < 18; y += 3) {
        ctx.fillStyle = i
          ? pick(["#546072", "#8890a0", "#646676"])
          : j === 2 || y < 4 + r() * 4
            ? pick(["#65ad33", "#97cd47", "#78be3a"])
            : pick(["#995e3e", "#c88b5b", "#774632"]);
        ctx.fillRect(x, y, 3, 3);
      }
    if (j === 1) {
      ctx.fillStyle = "#152e4044";
      ctx.fillRect(0, 0, 18, 18);
    }
  }
});
