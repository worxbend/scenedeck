// A segmented level meter shared by the mixer and the hero deck: the top
// segment is the peak lamp and the three below it run hot.

export function paintMeter(segments, level) {
  const lit = Math.round(level * segments.length);
  segments.forEach((seg, i) => {
    seg.toggleAttribute("data-on", i < lit);
    seg.toggleAttribute("data-hot", i >= segments.length - 4 && i < segments.length - 1);
    seg.toggleAttribute("data-peak", i === segments.length - 1);
  });
}
