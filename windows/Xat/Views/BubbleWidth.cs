using System;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Xat.Views;

/// <summary>Limits the bubble inside it to a share of the room its row has, and never to less than a minimum when that fits.</summary>
public sealed partial class BubbleWidth : Panel
{
    const double AtLeast = 520;
    const double Share = 0.8;

    protected override Size MeasureOverride(Size availableSize)
    {
        var limit = double.IsInfinity(availableSize.Width)
            ? AtLeast
            : Math.Min(availableSize.Width, Math.Max(AtLeast, availableSize.Width * Share));
        var bubble = Children[0];
        bubble.Measure(new Size(limit, availableSize.Height));
        return bubble.DesiredSize;
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        Children[0].Arrange(new Rect(new Point(), finalSize));
        return finalSize;
    }
}
