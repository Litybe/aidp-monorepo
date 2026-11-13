using Xunit;
using OrderService.Services;

public class AmountParserTests
{
    [Fact]
    public void Parse_Decimal_ReturnsValue()
    {
        var p = new AmountParser();
        Assert.Equal(12.34m, p.Parse("12.34"));
    }

    // TODO scenario 01: empty input should return 0, not throw.
}
