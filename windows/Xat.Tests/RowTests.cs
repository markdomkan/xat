using System.Collections.Generic;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class RowTests
{
    static MessageRow Row(MediaItem media) => new(Message("a", "", media: media), false, false);

    [TestMethod]
    [DataRow(1600u, 800u, 320.0, 160.0)]
    [DataRow(800u, 1600u, 160.0, 320.0)]
    [DataRow(200u, 100u, 200.0, 100.0)]
    [DataRow(3000u, 100u, 320.0, 80.0)]
    [DataRow(0u, 0u, 300.0, 220.0)]
    public void PhotosFitTheBubble(uint width, uint height, double shownWidth, double shownHeight)
    {
        var row = Row(Media(MediaType.Image, width, height));
        Assert.AreEqual((shownWidth, shownHeight), (row.VisualWidth, row.VisualHeight));
    }

    [TestMethod]
    public void PlaybackOnlyMovesItsRow()
    {
        var row = Row(Media(MediaType.Voice));
        var changes = new List<string?>();
        row.PropertyChanged += (_, e) => changes.Add(e.PropertyName);
        row.UpdatePlayback(new PlaybackState("other", false, 1, 5));
        Assert.IsEmpty(changes);

        row.UpdatePlayback(new PlaybackState("a", false, 2.5, 5));
        Assert.IsTrue(row.IsPlaying);
        Assert.AreEqual((0.5, "0:02"), (row.Progress, row.AudioTime));

        row.UpdatePlayback(new PlaybackState(null, false, 0, 0));
        Assert.IsFalse(row.IsPlaying);
        Assert.AreEqual((0.0, "0:05"), (row.Progress, row.AudioTime));
    }

    [TestMethod]
    public void ADeletedMessageShowsNothingElse()
    {
        var row = new MessageRow(Message("a", "secret", deleted: true, media: Media(MediaType.Image)), false, false);
        Assert.AreEqual("This message was deleted", row.Text);
        Assert.IsFalse(row.IsVisual || row.CanReply);
    }

    [TestMethod]
    [DataRow(0ul, "")]
    [DataRow(900ul, "900 B")]
    [DataRow(2048ul, "2 KB")]
    [DataRow(5ul * 1024 * 1024, "5 MB")]
    public void SizesAreReadable(ulong bytes, string shown) => Assert.AreEqual(shown, Format.Size(bytes));
}
