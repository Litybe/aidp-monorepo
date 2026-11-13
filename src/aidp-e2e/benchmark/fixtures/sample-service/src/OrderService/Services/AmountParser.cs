namespace OrderService.Services;

public class AmountParser
{
    // Scenario 01 BUG: throws on empty input instead of returning 0.
    public decimal Parse(string input)
    {
        return decimal.Parse(input, System.Globalization.CultureInfo.InvariantCulture);
    }
}
