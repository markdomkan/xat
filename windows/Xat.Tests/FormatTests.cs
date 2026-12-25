using Microsoft.VisualStudio.TestTools.UnitTesting;
using Xat.ViewModels;

namespace Xat.Tests;

[TestClass]
public class FormatTests
{
    [TestMethod]
    [DataRow(0ul, "")]
    [DataRow(900ul, "900 B")]
    [DataRow(2048ul, "2 KB")]
    [DataRow(5ul * 1024 * 1024, "5 MB")]
    public void SizesAreReadable(ulong bytes, string shown) => Assert.AreEqual(shown, Format.Size(bytes));
}
