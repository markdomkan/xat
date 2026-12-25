using System.Collections.Generic;
using System.Linq;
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
    public void MentionsStandApartInTheText()
    {
        var mentions = new[] { new MentionItem("1@lid", "Ana"), new MentionItem("2@lid", "Ana Puig") };
        var row = new MessageRow(Message("a", "hi @Ana Puig and @Ana!") with { Mentions = mentions }, false, true);
        CollectionAssert.AreEqual(
            new[] { ("hi ", false), ("@Ana Puig", true), (" and ", false), ("@Ana", true), ("!", false) },
            row.TextParts.ToArray());
        Assert.IsTrue(row.Shows(row.Item with { Mentions = [.. mentions] }));
        Assert.IsFalse(row.Shows(row.Item with { Mentions = [] }));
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
    public void TheWaveformFollowsTheLevels()
    {
        var levels = new byte[64];
        levels[0] = 50;
        levels[63] = 25;
        var bars = Row(Media(MediaType.Voice, waveform: levels)).WaveformBars;
        Assert.HasCount(36, bars);
        // The loudest level fills the height, and silence is still visible.
        Assert.AreEqual((1.0, 0.12, 0.5), (bars[0], bars[1], bars[35]));
    }

    [TestMethod]
    public void AShortWaveformFillsAllTheBars()
    {
        var bars = Row(Media(MediaType.Voice, waveform: [100, 50])).WaveformBars;
        Assert.HasCount(36, bars);
        Assert.AreEqual((1.0, 1.0, 0.5, 0.5), (bars[0], bars[17], bars[18], bars[35]));
    }

    [TestMethod]
    public void AnUnknownWaveformHasStableBars()
    {
        var bars = Row(Media(MediaType.Voice)).WaveformBars;
        Assert.HasCount(36, bars);
        Assert.IsTrue(bars.All(b => b is > 0 and < 0.5));
        CollectionAssert.AreEqual(bars, Row(Media(MediaType.Voice)).WaveformBars);
        Assert.IsEmpty(Row(Media(MediaType.Image)).WaveformBars);
    }

    [TestMethod]
    public void AnAudioShowsAndCopiesItsText()
    {
        var voice = Media(MediaType.Voice) with { Transcribing = "Transcribing…" };
        Assert.AreEqual(("Transcribing…", ""), (Row(voice).Transcript, Row(voice).TextToCopy));
        voice = voice with { Transcript = "hello", Transcribing = null };
        Assert.AreEqual(("hello", "hello"), (Row(voice).Transcript, Row(voice).TextToCopy));
        Assert.IsFalse(Row(Media(MediaType.Voice)).HasTranscript);
    }

    [TestMethod]
    public void ADeletedMessageShowsNothingElse()
    {
        var row = new MessageRow(Message("a", "secret", deleted: true, media: Media(MediaType.Image)), false, false);
        Assert.AreEqual("This message was deleted", row.Text);
        Assert.IsFalse(row.IsVisual || row.CanReply);
    }

    [TestMethod]
    public void ReactionsShowTheirNumberIfThereAreSeveral()
    {
        ReactionItem[] reactions = [new("👍", true, ["You", "Ana"]), new("🙏", false, ["Pol"])];
        var row = new MessageRow(Message("a", reactions: reactions), false, true);
        Assert.AreEqual("👍 2  🙏", row.ReactionsText);
        Assert.IsTrue(row.HasMyReaction && row.IsMyReaction("👍"));
        Assert.IsFalse(row.IsMyReaction("🙏"));

        string[] many = ["1", "2", "3", "4", "5", "6"];
        row = new MessageRow(Message("a", reactions: [.. many.Select(e => new ReactionItem(e, false, ["Pol"]))]), false, true);
        Assert.AreEqual("1  2  3  4  5  …", row.ReactionsText);
    }

    [TestMethod]
    [DataRow(0ul, "")]
    [DataRow(900ul, "900 B")]
    [DataRow(2048ul, "2 KB")]
    [DataRow(5ul * 1024 * 1024, "5 MB")]
    public void SizesAreReadable(ulong bytes, string shown) => Assert.AreEqual(shown, Format.Size(bytes));
}
