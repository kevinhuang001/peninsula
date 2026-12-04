use super::*;

impl Renderer<'_> {
    pub(super) fn flow(
        &mut self,
        ui: &Ui,
        children: &[ViewNode],
        flow: Flow,
        available: Vec2,
        horizontal: bool,
        depth: usize,
    ) -> Layout {
        let children = &children[..children.len().min(MAX_CHILDREN)];
        let main = usize::from(!horizontal);
        let cross = 1 - main;
        let gap = point(flow.gap.unwrap_or(self.theme.gap));
        let line_gap = point(flow.line_gap.unwrap_or(gap));
        let mut lengths = Vec::with_capacity(children.len());
        let mut weights = Vec::with_capacity(children.len());
        let mut lines = vec![0];
        let mut occupied = 0.0;
        for (index, child) in children.iter().enumerate() {
            let axes = axes(node_size(child));
            let weight = match axes[main].mode {
                Size::Fill(weight) if !(horizontal && self.intrinsic_width) => point(weight),
                _ => 0.0,
            };
            let mut force = [None; 2];
            if weight > 0.0 {
                force[main] = Some(axes[main].min);
            }
            if !(flow.wrap || cross == 0 && self.intrinsic_width)
                && stretch_cross(&axes[cross], flow.align)
            {
                force[cross] = Some(available[cross]);
            }
            let basis = self.measure(ui, child, available, force, depth)[main];
            if flow.wrap
                && index > *lines.last().unwrap()
                && occupied + gap + basis > available[main]
            {
                lines.push(index);
                occupied = 0.0;
            }
            if index > *lines.last().unwrap() {
                occupied += gap;
            }
            occupied += basis;
            lengths.push(basis);
            weights.push(weight);
        }
        lines.push(children.len());
        let mut result = Layout::default();
        let mut cross_at = 0.0;
        for (line_index, line) in lines.windows(2).enumerate() {
            let (start, end) = (line[0], line[1]);
            if start == end {
                continue;
            }
            let count = end - start;
            let base = lengths[start..end].iter().sum::<f32>() + gap * (count - 1) as f32;
            let limits: Vec<_> = children[start..end]
                .iter()
                .map(|child| axes(node_size(child))[main].max)
                .collect();
            distribute(
                &mut lengths[start..end],
                &weights[start..end],
                &limits,
                available[main] - base,
            );
            let mut sizes = Vec::with_capacity(count);
            for index in start..end {
                let child = &children[index];
                let mut force = [None; 2];
                if weights[index] > 0.0 {
                    force[main] = Some(lengths[index]);
                }
                if !(flow.wrap || cross == 0 && self.intrinsic_width)
                    && stretch_cross(&axes(node_size(child))[cross], flow.align)
                {
                    force[cross] = Some(available[cross]);
                }
                let size = self.measure(ui, child, available, force, depth);
                sizes.push(size);
            }
            let cross_used = sizes.iter().map(|size| size[cross]).fold(0.0, f32::max);
            let line_cross = if flow.wrap {
                cross_used
            } else {
                available[cross].max(cross_used)
            };
            let used = sizes.iter().map(|size| size[main]).sum::<f32>() + gap * (count - 1) as f32;
            let free = (available[main] - used).max(0.0);
            let (mut main_at, gap) = match flow.justify {
                Justify::Start => (0.0, gap),
                Justify::Center => (free * 0.5, gap),
                Justify::End => (free, gap),
                Justify::SpaceBetween => (0.0, gap + free / (count - 1).max(1) as f32),
            };
            if line_index > 0 {
                cross_at += line_gap;
            }
            for (relative, mut size) in sizes.into_iter().enumerate() {
                let index = start + relative;
                let mut at = Pos2::ZERO;
                at[main] = main_at;
                if !(cross == 0 && self.intrinsic_width)
                    && flow.wrap
                    && stretch_cross(&axes(node_size(&children[index]))[cross], flow.align)
                {
                    let bounded = axes(node_size(&children[index]))[cross].bound(line_cross);
                    // The line determines this allocation after its natural height is known.
                    // Keep the measured main-axis allocation; it determined wrapping.
                    size[cross] = children[index]
                        .size
                        .aspect_ratio
                        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
                        .map_or(bounded, |_| size[cross]);
                }
                at[cross] = cross_at + offset(flow.align, line_cross - size[cross]);
                result.push(index, at, size);
                main_at += size[main] + gap;
            }
            cross_at += cross_used;
            result.size[main] = result.size[main].max(used);
        }
        result.size[cross] = cross_at;
        result
    }
}
