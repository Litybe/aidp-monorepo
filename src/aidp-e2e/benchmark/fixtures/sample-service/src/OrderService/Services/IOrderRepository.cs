using OrderService.Models;

namespace OrderService.Services;

public interface IOrderRepository
{
    Order? GetById(string id);
    IEnumerable<Order> ListByCustomer(string customerId);
    void Save(Order order);
}

public class InMemoryOrderRepository : IOrderRepository
{
    private readonly Dictionary<string, Order> _orders = new();
    public Order? GetById(string id) => _orders.GetValueOrDefault(id);
    public IEnumerable<Order> ListByCustomer(string customerId)
        => _orders.Values.Where(o => o.CustomerId == customerId);
    public void Save(Order order) => _orders[order.Id] = order;
}
